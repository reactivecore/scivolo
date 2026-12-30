// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Type members, aliases and type parameters (dotty's `typedTypeDef`, `typedTypeBoundsTree`, and
//! the `TypeDefCompleter` side of their infos).

use super::Typer;
use super::type_lambdas::over_params;
use crate::ctx::Ctx;
use crate::defn::type_ref;
use crate::tpd::{List as TList, TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The info of type definition `sym` with right-hand side `rhs`: bounds for an abstract type
    /// or a type parameter, else an alias; its typed tree is kept for typing `rhs`.
    pub fn type_def_info(&mut self, rhs: NodeId, ctx: Ctx) -> TypeId {
        let lambda = matches!(self.ast.tree(rhs), Tree::LambdaTypeTree { .. });
        let typed = self.typed_type(rhs, ctx);
        self.typed_ahead(rhs, typed, ctx);
        let mut tpe = self.tpd.tpe(typed);
        if !lambda
            && let Some(c) = self.u.sym_of(tpe)
            && self.u.is_class(c)
            && !self.u.type_params(c).is_empty()
        {
            match self.eta_expanded(c, tpe) {
                Ok(expanded) => {
                    tpe = expanded;
                    let node = self.tpd.get_mut(typed);
                    (node.tpe, node.sym) = (Some(expanded), None);
                }
                Err(what) => {
                    self.unsupported(rhs, what);
                    return self.u.intern_type(Type::Error);
                }
            }
        }
        match *self.u.ty(tpe) {
            Type::Bounds(..) => self.bounds_not_cyclic(tpe, rhs, ctx),
            Type::Lambda { .. } if lambda => tpe,
            _ if matches!(self.ast.tree(rhs), Tree::DerivedTypeTree { .. }) => tpe,
            _ => self.u.intern_type(Type::Alias(tpe)),
        }
    }

    /// The info of type member or type parameter `sym` with right-hand side `rhs`.
    pub fn type_member_info(&mut self, sym: SymbolId, rhs: NodeId, ctx: Ctx) -> TypeId {
        match self.u.symbol(sym).flags.has(tasty::tags::OPAQUE) {
            true => self.opaque_info(sym, rhs, ctx),
            false => self.type_def_info(rhs, ctx),
        }
    }

    /// The info of opaque type `sym` with right-hand side `rhs`: its declared bounds, else
    /// `Nothing..Any`; its alias is recorded apart (dotty's `opaqueToBounds`).
    fn opaque_info(&mut self, sym: SymbolId, rhs: NodeId, ctx: Ctx) -> TypeId {
        let error = self.u.intern_type(Type::Error);
        let typed = self.typed_type(rhs, ctx);
        self.typed_ahead(rhs, typed, ctx);
        let alias = self.tpd.tpe(typed);
        let (lo, hi) = match *self.tpd.tree(typed) {
            T::LambdaTypeTree { tparams, body } => self.lambda_bounds(alias, tparams, body),
            T::TypeBoundsTree { lo, hi, .. } => (self.tpd.tpe(lo), self.tpd.tpe(hi)),
            _ => (tasty::NOTHING, tasty::ANY),
        };
        let (lambda, body) = self.u.lambda(alias).map_or((false, alias), |l| (true, l.result));
        if self.is_context_function_type(body) {
            self.error_at(self.ast.span(rhs), "context function type cannot have opaque aliases");
        }
        if !lambda && self.type_arity(alias) > 0 {
            self.unsupported(rhs, "opaque alias of a type constructor");
            return error;
        }
        self.u.set_opaque_alias(sym, alias);
        self.u.intern_type(Type::Bounds(lo, hi))
    }

    /// Reports opaque type `sym` with right-hand side `rhs` if its alias does not lie within its
    /// bounds as its owner sees them, where the opaque types beside it are their aliases, as for
    /// `opaque type T <: U = Int; opaque type U = Int` (dotty's `checkGoodBounds` in `PostTyper`).
    fn check_opaque_alias(&mut self, sym: SymbolId, rhs: NodeId) {
        let info = self.u.info(sym);
        let (Some(alias), Some((lo, hi))) = (self.u.opaque_alias(sym), self.u.bounds(info)) else { return };
        let outer = self.u.set_comparison_owner(Some(sym));
        let within = self.completing_types(|t| t.u.is_subtype(lo, alias) && t.u.is_subtype(alias, hi));
        self.u.set_comparison_owner(outer);
        if within {
            return;
        }

        let this = self.u.intern_type(Type::Sym(None, sym));
        let recursive = self.u.any_part(hi, &mut |u, x| x == this || u.sym_of(x) == Some(sym));
        if recursive || self.u.lambda(alias).is_some() {
            self.unsupported(rhs, "opaque alias outside its bounds");
            return;
        }
        self.report_opaque_outside_bounds(sym, self.ast.span(rhs), alias, (lo, hi));
    }

    /// The bounds of the opaque type lambda `alias` of parameters `tparams` and body `body`:
    /// the body's declared bounds as lambdas over the same parameters, a lower `Nothing` kept
    /// (dotty's `HKTypeLambda.boundsFromParams`).
    fn lambda_bounds(&mut self, alias: TypeId, tparams: TList, body: TNodeId) -> (TypeId, TypeId) {
        let Some((binder, params)) = self.u.lambda(alias).map(|l| (l.binder, l.params.to_vec())) else {
            return (tasty::NOTHING, tasty::ANY);
        };
        let syms: Vec<SymbolId> = self.tpd.items(tparams).iter().filter_map(|&p| self.tpd.sym(p)).collect();
        let (lo, hi) = match *self.tpd.tree(body) {
            T::TypeBoundsTree { lo, hi, .. } => (self.tpd.tpe(lo), self.tpd.tpe(hi)),
            _ => (tasty::NOTHING, tasty::ANY),
        };
        let lambda = |u: &mut tasty::Universe, t: TypeId| {
            let result = over_params(u, &syms, binder, t);
            u.intern_lambda(binder, &params, result)
        };
        let nothing = self.u.is_nothing_bound(lo);
        let lo = if nothing { lo } else { lambda(self.u, lo) };
        (lo, lambda(self.u, hi))
    }

    pub fn typed_type_def(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        let Tree::TypeDef { name, rhs, .. } = *self.ast.tree(id) else { unreachable!() };
        let sym = self.syms.by_tree.get(&id).copied();
        if let Some(s) = sym {
            self.complete(s);
            self.check_opaque_alias(s, rhs);
            let def = self.u.symbol(s);
            if def.kind == Kind::Type && def.owner.is_some_and(|o| !self.u.is_type_symbol(o)) {
                self.check_good_bounds(s, self.ast.span(id).focus());
            }
        }
        let rhs = self.typed_type(rhs, sym.map_or(ctx, |s| ctx.with_owner(s)));
        let span = self.ast.span(id);
        self.tpd.node(T::TypeDef { name, rhs }, span, None, sym)
    }

    /// `>: lo <: hi`, a missing bound `Nothing` or `Any` placed as dotty's `envelope` places a
    /// child without a span: at the end of the children before it, else at the start of those
    /// after it, else at the bounds' start.
    pub fn typed_type_bounds(
        &mut self,
        id: NodeId,
        lo: Option<NodeId>,
        hi: Option<NodeId>,
        alias: Option<NodeId>,
        ctx: Ctx,
    ) -> TNodeId {
        let span = self.ast.span(id);
        let typed_lo = lo.map(|l| self.typed_type(l, ctx));
        let typed_hi = hi.map(|h| self.typed_type(h, ctx));
        let alias = alias.map(|a| self.typed_type(a, ctx));
        let after_lo = [typed_hi, alias].into_iter().flatten().map(|t| self.tpd.span(t)).find(|s| s.exists());
        let lo = match typed_lo {
            Some(l) => l,
            None => {
                let nothing = type_ref(self.u, self.u.defn().nothing);
                self.type_tree(nothing, after_lo.unwrap_or(span).start_pos(), false)
            }
        };
        let hi = match typed_hi {
            Some(h) => h,
            None => {
                let any = type_ref(self.u, self.u.defn().any);
                let lo_span = self.tpd.span(lo);
                let at =
                    if typed_lo.is_some() && lo_span.exists() { lo_span.end_pos() } else { span.start_pos() };
                self.type_tree(any, at, false)
            }
        };
        let tpe = match alias {
            Some(a) => self.tpd.tpe(a),
            None => {
                let (l, h) = (self.tpd.tpe(lo), self.tpd.tpe(hi));
                self.u.intern_type(Type::Bounds(l, h))
            }
        };
        self.tpd.node(T::TypeBoundsTree { lo, hi, alias }, span, Some(tpe), None)
    }
}
