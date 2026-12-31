// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Control flow: `if`, `while`, `return` (dotty's `typedIf`, `typedWhileDo`, `typedReturn`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use syntax::ast::{NodeId, Span};
use tasty::{Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    pub fn boolean(&mut self) -> TypeId {
        let boolean = self.resolve_full_name("scala.Boolean", true).expect("scala.Boolean");
        type_ref(self.u, boolean)
    }

    pub fn unit_type(&mut self) -> TypeId {
        type_ref(self.u, self.defn.unit)
    }

    pub fn typed_if(
        &mut self,
        id: NodeId,
        (cond, thenp, elsep, inline): (NodeId, NodeId, Option<NodeId>, bool),
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let span = self.ast.span(id);
        if inline {
            self.check_in_inline_context("inline if", span, ctx);
        }
        let boolean = self.boolean();
        let cond = self.typed(cond, Pt::Type(boolean), ctx);
        let Some(elsep) = elsep else {
            let unit = self.unit_type();
            let then_ctx = self.nullable_ctx_if(cond, true, ctx);
            let thenp = self.typed(thenp, Pt::Type(unit), then_ctx);
            let elsep = self.build().literal(Constant::Unit, span.end_pos());
            return self.tpd.node(T::If { cond, thenp, elsep, inline }, span, Some(unit), None);
        };
        let branch_pt = match pt {
            _ if self.is_incomplete(elsep) => Pt::Type(self.unit_type()),
            Pt::Fun(_) | Pt::PolyFun(_) => Pt::Any,
            pt => pt,
        };
        let before = self.before_harmonic();
        let (then_ctx, else_ctx) =
            (self.nullable_ctx_if(cond, true, ctx), self.nullable_ctx_if(cond, false, ctx));
        let branches = vec![self.typed(thenp, branch_pt, then_ctx), self.typed(elsep, branch_pt, else_ctx)];
        let (thenp, elsep) = match self.harmonic(branches, branch_pt, Some(before), ctx) {
            Ok(h) => (h[0], h[1]),
            Err(what) => return self.unsupported(id, what),
        };
        let (a, b) = (self.tpd.tpe(thenp), self.tpd.tpe(elsep));
        let (a, b) = (self.with_widened_members(a), self.with_widened_members(b));
        let tpe = self.branch_lub(a, b);
        let (thenp, elsep) = (self.gadt_adapted_branch(thenp, tpe), self.gadt_adapted_branch(elsep, tpe));
        self.tpd.node(T::If { cond, thenp, elsep, inline }, span, Some(tpe), None)
    }

    /// Determines the least upper bound of branch types `a` and `b` of an `if`, `match` or `try`,
    /// the unit's type members they name completed first, as `type Result = Late` declared after
    /// `if c then this else seenFrom(s)`.
    pub fn branch_lub(&mut self, a: TypeId, b: TypeId) -> TypeId {
        self.complete_named_type_members(a, b);
        self.u.lub_in(a, b, &mut self.constraint)
    }

    /// Determines the least upper bound of `types`, those of the cases of a `match` or of a `try`
    /// and its cases: unlike that of the branches of an `if`, the union of `H().g` and `G[T]` for
    /// `val g: G[T]` is not taken for `G[T]` (dotty's `TypeComparer.lub` of a list).
    pub fn cases_lub(&mut self, types: &[TypeId]) -> TypeId {
        let lub = types.iter().fold(NOTHING, |acc, &t| self.branch_lub(acc, t));
        self.with_widened_members(lub)
    }

    /// Replaces in union `t` with type variables the members of values that are no paths by their
    /// types, as `H().g` by `G[T]`; another type stays.
    fn with_widened_members(&mut self, t: TypeId) -> TypeId {
        if !matches!(self.u.ty(t), Type::Or(..)) || !self.u.has_var(t) {
            return t;
        }
        let parts = self.u.operands(t, true);
        if !parts.iter().any(|&p| self.u.is_unstable_member(p)) {
            return t;
        }
        parts.into_iter().fold(NOTHING, |acc, p| {
            let widened = if self.u.is_unstable_member(p) { self.u.widen(p) } else { p };
            self.branch_lub(acc, widened)
        })
    }

    /// Reports `what` at `span` unless `ctx` is in an inline method (dotty's
    /// `checkInInlineContext`).
    pub fn check_in_inline_context(&mut self, what: &str, span: Span, ctx: Ctx) {
        if self.enclosing_inline(ctx.owner).is_none() {
            self.error_at(span, format!("{what} can only be used in an inline method"));
        }
    }

    /// Whether else-branch `elsep` ends in an `if` without `else`.
    fn is_incomplete(&self, elsep: NodeId) -> bool {
        match *self.ast.tree(elsep) {
            syntax::ast::Tree::If { elsep: None, .. } => true,
            syntax::ast::Tree::If { elsep: Some(e), .. } => self.is_incomplete(e),
            _ => false,
        }
    }

    pub fn typed_while(&mut self, id: NodeId, cond: NodeId, body: NodeId, ctx: Ctx) -> TNodeId {
        let ctx = self.while_ctx(self.ast.span(id), ctx);
        let boolean = self.boolean();
        let cond = self.typed(cond, Pt::Type(boolean), ctx);
        let unit = self.unit_type();
        let body_ctx = self.nullable_ctx_if(cond, true, ctx);
        let body = self.typed(body, Pt::Type(unit), body_ctx);
        let span = self.ast.span(id);
        self.tpd.node(T::WhileDo { cond, body }, span, Some(unit), None)
    }

    /// `return e` from the enclosing method, whose result type is declared or inherited.
    pub fn typed_return(&mut self, id: NodeId, expr: Option<NodeId>, ctx: Ctx) -> TNodeId {
        let Some(method) = self.enclosing_method(ctx.owner) else {
            return self.unsupported(id, "return outside a method");
        };
        if self.u.symbol(method).flags.has(tasty::tags::INLINE) {
            return self.unsupported(id, "return from an inline method");
        }
        let Some(&result) = self.syms.def_results.get(&method).filter(|_| self.has_declared_result(method))
        else {
            return self.unsupported(id, "return from a method without a result type");
        };
        let span = self.ast.span(id);
        let expr = match expr {
            Some(e) => self.typed(e, Pt::Type(result), ctx),
            None => {
                let unit = self.build().literal(Constant::Unit, span);
                self.adapt(unit, Pt::Type(result), ctx)
            }
        };
        self.build().return_(expr, method, span)
    }

    /// The method `owner` is in, not a constructor or a lambda (dotty's `isRealMethod`).
    fn enclosing_method(&self, owner: SymbolId) -> Option<SymbolId> {
        let mut o = Some(owner);
        while let Some(s) = o {
            let sym = self.u.symbol(s);
            match sym.kind {
                Kind::Def if sym.name != nme::CONSTRUCTOR && sym.name != nme::ANON_FUN => return Some(s),
                Kind::Class | Kind::Package => return None,
                _ => o = sym.owner,
            }
        }
        None
    }

    fn has_declared_result(&self, method: SymbolId) -> bool {
        self.syms.declared_results.contains(&method)
    }
}
