// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Value and method definitions (dotty's `typedValDef`, `typedDefDef`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use syntax::diag::{ErrorMessageId, Message};
use tasty::{SymbolId, Type};

/// The warning on an inline given alias whose right-hand side is a function literal (dotty's
/// `InlineGivenShouldNotBeFunction`).
const INLINE_GIVEN_FUNCTION: &str = "An inline given alias with a function value as right-hand side can significantly increase\ngenerated code size. You should either drop the `inline` or rewrite the given with an\nexplicit `apply` method.";

impl Typer<'_> {
    pub fn typed_val_def(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        let Tree::ValDef { name, tpt, rhs, .. } = *self.ast.tree(id) else { unreachable!() };
        self.check_non_root_name(id, name);
        let sym = self.syms.by_tree.get(&id).copied();
        let info = sym.map(|s| {
            self.complete(s);
            self.u.info(s)
        });
        let rhs_ctx = sym.map_or(ctx, |s| ctx.with_owner(s));
        let typed_tpt = match self.ready(tpt, rhs_ctx) {
            Some(typed) => typed,
            None => self.typed_tpt(tpt, info, rhs_ctx),
        };
        let pt = info.map_or(Pt::Any, Pt::Type);
        let Some(rhs_id) = self.non_deferred_rhs(sym, rhs, rhs_ctx) else {
            return self.unsupported(id, "deferred given of another deferred");
        };
        let rhs = rhs_id.map(|r| match *self.ast.tree(r) {
            Tree::Ident { name } if self.text(name.name) == nme::WILDCARD => {
                self.default_initializer(id, r, sym, info)
            }
            _ => self.typed(r, pt, rhs_ctx),
        });
        self.share_trees((tpt, typed_tpt), rhs_id.zip(rhs), sym);
        let span = self.ast.span(id);
        let inline = sym.is_some_and(|s| {
            let rejected = self.syms.flags_of(s).is_one_of(f::MUTABLE.or(f::PARAM_ACCESSOR));
            let s = self.u.symbol(s);
            s.flags.has(tasty::tags::INLINE) && s.kind == tasty::Kind::Val && !rejected
        });
        let constant = info.is_some_and(|t| matches!(self.u.ty(t), Type::Constant(..) | Type::Str(_)));
        let in_inline_method = std::iter::successors(Some(ctx.owner), |&o| self.u.symbol(o).owner).any(|o| {
            self.u.symbol(o).kind == tasty::Kind::Def && self.u.symbol(o).flags.has(tasty::tags::INLINE)
        });
        if inline && !in_inline_method && (!constant || rhs.is_some_and(|r| !self.is_inline_value_rhs(r))) {
            return self.unsupported(id, "inline value of a type that is not constant or impure");
        }
        self.tpd.node(T::ValDef { name, tpt: typed_tpt, rhs }, span, None, sym)
    }

    /// The `_` right-hand side `rhs` of variable field `vdef`, of the field's type `info`.
    fn default_initializer(
        &mut self,
        vdef: NodeId,
        rhs: NodeId,
        sym: Option<SymbolId>,
        info: Option<tasty::TypeId>,
    ) -> TNodeId {
        let Tree::Ident { name } = *self.ast.tree(rhs) else { unreachable!("a wildcard") };
        let field = sym.filter(|&s| {
            let class_member = self.u.symbol(s).owner.is_some_and(|o| self.u.is_class(o));
            class_member && self.syms.flags.get(&s).is_some_and(|f| f.is(syntax::ast::flags::MUTABLE))
        });
        match (field, info) {
            (Some(_), Some(tpe)) => {
                let named = self.u.sym_of(tpe);
                self.tpd.node(T::Ident { name }, self.ast.span(rhs), Some(tpe), named)
            }
            _ => self.unsupported(vdef, "`_` other than as a variable field's value"),
        }
    }

    /// Type tree `tpt`, or, if the source gives none, an inferred one of type `info`.
    fn typed_tpt(&mut self, tpt: NodeId, info: Option<tasty::TypeId>, ctx: Ctx) -> TNodeId {
        if self.is_inferred_tpt(tpt) {
            let tpe = info.unwrap_or_else(|| self.u.intern_type(Type::Error));
            let span = self.ast.span(tpt);
            return self.type_tree(tpe, span, true);
        }
        self.typed_type(tpt, ctx)
    }

    pub fn typed_def_def(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        let Tree::DefDef { name, tpt, rhs, .. } = *self.ast.tree(id) else { unreachable!() };
        self.check_non_root_name(id, name);
        let sym = self.syms.by_tree[&id];
        self.complete(sym);
        self.check_update_method(sym, id);
        let mctx = self.method_ctx(sym, ctx);
        self.enter_params(sym, id, mctx);
        let mut typed_clauses = Vec::new();
        for clause in self.def_clauses(id) {
            let params: Vec<TNodeId> = clause
                .iter()
                .map(|&p| match self.ast.tree(p) {
                    Tree::TypeDef { .. } => self.typed_type_def(p, mctx),
                    _ => self.typed_val_def(p, mctx),
                })
                .collect();
            typed_clauses.push(self.tpd.list(&params));
        }
        let paramss = self.tpd.clauses(&typed_clauses);
        let result = self.def_result(sym);
        let tpt = self.typed_tpt(tpt, Some(result), mctx);
        self.place_default_getter_annotation(sym, tpt);
        self.check_implicit_conversion_def(sym, self.ast.span(id), ctx);
        let owner = self.u.symbol(sym).owner;
        if rhs.is_some()
            && self.u.symbol(sym).name == nme::CONSTRUCTOR
            && owner.is_some_and(|o| self.u.is_trait(o))
        {
            self.error_at(self.ast.span(id), "Traits cannot have secondary constructors");
        }
        let erasure_mark = self.late.erasure.items.len();
        let linked = self.link_constructor_params(sym, id);
        let untyped_rhs = rhs;
        let mut rhs = rhs.map(|r| {
            let typed = self.typed_def_rhs((id, sym), r, result, mctx);
            self.without_opaque_ascription(typed)
        });
        self.unlink_constructor_params(linked);
        if let Some(r) = rhs
            && self.u.symbol(sym).name == nme::CONSTRUCTOR
            && !self.calls_preceding_constructor(r, sym)
        {
            return self.unsupported(id, "secondary constructor calling a later constructor");
        }
        if let Some(r) =
            rhs.filter(|_| self.u.symbol(sym).name == nme::CONSTRUCTOR && self.features.capture_checking())
        {
            self.record_param_aliases(sym, r);
        }
        let flags = self.u.symbol(sym).flags;
        if flags.has(tasty::tags::INLINE) && self.u.symbol(sym).name == nme::CONSTRUCTOR {
            return self.unsupported(id, "inline constructor");
        }
        if flags.has(tasty::tags::INLINE) {
            self.drop_late_diagnostics_of_inline_body(erasure_mark);
            if self.u.has_recorded_annotation(sym, crate::defn::TAILREC) {
                return self.unsupported(id, "tailrec inline method");
            }
            if flags.has(tasty::tags::GIVEN)
                && let Some(r) = untyped_rhs.filter(|&r| self.is_function_in_blocks(r))
            {
                let msg =
                    Message::syntax(ErrorMessageId::InlineGivenShouldNotBeFunction, INLINE_GIVEN_FUNCTION);
                self.warning_at(self.ast.span(r), msg);
            }
            if let Some(r) = rhs.filter(|_| flags.has(tasty::tags::MACRO)) {
                self.check_macro_body(id, r);
            }
            if !flags.has(tasty::tags::TRANSPARENT) {
                rhs = rhs.map(|r| self.inline_body(r, tpt));
            }
            if let Some(r) = rhs {
                self.make_inlineable(r, sym, mctx);
            }
        }
        let def = self.tpd.node(T::DefDef { name, paramss, tpt, rhs }, self.ast.span(id), None, Some(sym));
        if flags.has(tasty::tags::INLINE) {
            self.inline_defs.insert(sym, super::InlineDef::Typed(def));
        }
        def
    }

    /// Whether `rhs` is a function literal inside blocks without statements (dotty's
    /// `stripBlock(rhs).isInstanceOf[Function]`).
    fn is_function_in_blocks(&self, rhs: NodeId) -> bool {
        match *self.ast.tree(rhs) {
            Tree::Function { .. } => true,
            Tree::Block { stats, expr: Some(e) } if self.ast.items(stats).is_empty() => {
                self.is_function_in_blocks(e)
            }
            _ => false,
        }
    }

    /// Inline method body `rhs` ascribed its result type tree `tpt` (dotty's `wrapRHS`).
    fn inline_body(&mut self, rhs: TNodeId, tpt: TNodeId) -> TNodeId {
        let span = self.tpd.span(tpt).union(self.tpd.span(rhs)).to_synthetic();
        let tpe = self.tpd.tpe(tpt);
        self.tpd.node(T::Typed { expr: rhs, tpt }, span, Some(tpe), None)
    }

    /// The parameter clauses of method definition `id`.
    pub fn def_clauses(&self, id: NodeId) -> Vec<Vec<NodeId>> {
        let Tree::DefDef { paramss, .. } = *self.ast.tree(id) else { return Vec::new() };
        self.ast.clause_items(paramss).iter().map(|&l| self.ast.items(l).to_vec()).collect()
    }

    /// The result type of method `sym`'s definition; `Unit` for a constructor.
    fn def_result(&mut self, sym: SymbolId) -> tasty::TypeId {
        if self.u.symbol(sym).name == nme::CONSTRUCTOR {
            return crate::defn::type_ref(self.u, self.defn.unit);
        }
        match self.syms.def_results.get(&sym) {
            Some(&t) => t,
            None => self.u.intern_type(Type::Error),
        }
    }
}
