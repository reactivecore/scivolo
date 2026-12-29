// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The types of retyped nodes, recomputed from their retyped children (dotty's `InlineTyper`).

use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Node `t`, whose children are retyped, retyped itself.
    pub fn retyped(&mut self, t: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        let applied = matches!(self.tpd.tree(t), T::Apply { .. });
        let t = self.beta_reduce(t, owner)?;
        match *self.tpd.tree(t) {
            T::Select { .. } | T::Apply { .. } => {
                self.fold_constants(t);
                let method =
                    |u: &tasty::Universe, x| matches!(u.ty(x), Type::Method { .. } | Type::Poly { .. });
                if applied && !method(self.u, self.tpd.tpe(t)) {
                    self.normalize_type_of(t);
                }
                let t = self.const_to_literal(t);
                self.specialize_eq(t);
                Ok(t)
            }
            _ if applied => Ok(self.const_to_literal(t)),
            T::Block { stats, expr } => {
                let locals: Vec<SymbolId> =
                    self.tpd.items(stats).iter().filter_map(|&s| self.tpd.sym(s)).collect();
                let tpe = self.tpd.tpe(expr);
                if !locals.iter().any(|&l| self.mentions(tpe, l)) {
                    self.tpd.get_mut(t).tpe = Some(tpe);
                } else if let Some(avoided) = self.avoid(tpe, &locals) {
                    let expr = self.ascribed(expr, avoided);
                    self.tpd.get_mut(t).tree = T::Block { stats, expr };
                    self.tpd.get_mut(t).tpe = Some(avoided);
                }
                Ok(t)
            }
            T::Inlined { expansion: inner, .. } | T::NamedArg { arg: inner, .. } => {
                self.tpd.get_mut(t).tpe = Some(self.tpd.tpe(inner));
                Ok(t)
            }
            T::Match { cases: parts, .. } | T::Alternative { trees: parts } => {
                let parts = self.tpd.items(parts).to_vec();
                self.tpd.get_mut(t).tpe = Some(crate::tpd::lub_of(self.tpd, self.u, &parts));
                Ok(t)
            }
            T::Try { expr, cases, .. } => {
                let parts = [&[expr][..], self.tpd.items(cases)].concat();
                self.tpd.get_mut(t).tpe = Some(crate::tpd::lub_of(self.tpd, self.u, &parts));
                Ok(t)
            }
            T::ValDef { rhs, .. } if self.is_local_inline_val(t) && !self.in_inline_method(owner) => {
                let Some(s) = self.tpd.sym(t) else { return Ok(t) };
                let info = self.u.info(s);
                let info = self.u.normalized(info);
                let constant = matches!(self.u.ty(info), Type::Constant(..) | Type::Str(_));
                if !constant || rhs.is_some_and(|r| !self.pure().is_pure_expr(r)) {
                    let span = self.tpd.span(t);
                    return Err((span, "inline value of a type that is not constant or impure").into());
                }
                Ok(t)
            }
            T::ValDef { .. } => {
                if let Some(s) = self.tpd.sym(t) {
                    let info = self.u.info(s);
                    let info = crate::typer::simplify::normalize_all(self.u, info);
                    self.u.set_info(s, info);
                }
                Ok(t)
            }
            T::TypeApply { .. } => {
                let tpe = self.tpd.tpe(t);
                if matches!(self.u.ty(tpe), Type::Method { .. } | Type::Poly { .. }) {
                    return Ok(t);
                }
                self.tpd.get_mut(t).tpe = Some(crate::typer::simplify::fully_simplified(self.u, tpe));
                Ok(self.class_literal(t).unwrap_or(t))
            }
            T::Typed { .. } => {
                self.normalize_type_of(t);
                Ok(t)
            }
            _ => Ok(t),
        }
    }

    /// Ascribes `t` type `tpe`, the result of a block for one (dotty's `ascribeType` in
    /// `ensureNoLocalRefs`).
    fn ascribed(&mut self, t: TNodeId, tpe: TypeId) -> TNodeId {
        if let T::Block { stats, expr } = *self.tpd.tree(t)
            && !matches!(self.tpd.tree(expr), T::Closure { .. })
        {
            let expr = self.ascribed(expr, tpe);
            let span = self.tpd.span(t);
            return self.tpd.node(T::Block { stats, expr }, span, Some(tpe), None);
        }
        let span = self.tpd.span(t);
        let tpt = self.tpd.node(T::TypeTree { inferred: true }, span.end_pos(), Some(tpe), None);
        self.tpd.node(T::Typed { expr: t, tpt }, span.to_synthetic(), Some(tpe), None)
    }

    /// Gives `t` its type with match types reduced.
    pub fn normalize_type_of(&mut self, t: TNodeId) {
        if let Some(tpe) = self.tpd.get(t).tpe {
            self.tpd.get_mut(t).tpe = Some(crate::typer::simplify::normalize_all(self.u, tpe));
        }
    }

    /// Whether `owner` is or is nested in an inline method (dotty's `inInlineMethod`).
    fn in_inline_method(&self, owner: SymbolId) -> bool {
        std::iter::successors(Some(owner), |&o| self.u.symbol(o).owner).any(|o| self.is_inline_method(o))
    }
}
