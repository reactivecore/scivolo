// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! `using` clauses of calls and of partial applications after lifted arguments.

use super::super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::MAX_IMPLEMENTED_ARITY;

impl Typer<'_> {
    /// Interpolates the type variables of id `from` or later again and zonks the type if
    /// `adapted`, the adaptation of `tree` to `pt`, applies it (dotty's `readaptSimplified`).
    pub fn reinterpolate(
        &mut self,
        (tree, adapted): (TNodeId, TNodeId),
        pt: Pt,
        from: usize,
    ) -> Result<(), Refusal> {
        match *self.tpd.tree(adapted) {
            T::Apply { fun, .. }
                if adapted != tree && self.tpd.meth_part(fun) == self.tpd.meth_part(tree) =>
            {
                Ok(self.interpolate_zonked(adapted, pt, from)?)
            }
            _ => Ok(()),
        }
    }

    /// Applies function `f` to the arguments of its leading `using` clauses, unless the call
    /// passes them itself as in `f(using x)`, flagged by `using`, which applies a primary
    /// constructor to its empty first clause, as `new C(using 1)` of `class C(implicit i: Int)`
    /// (dotty's `adaptToArgs` without a `matchingApply`); `pt` is what `f` is adapted to.
    pub fn with_using_args(
        &mut self,
        mut f: TNodeId,
        using: bool,
        pt: Pt,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        if using {
            return Ok(self.empty_constructor_clause_applied(f).unwrap_or(f));
        }
        while self.takes_using(f) {
            f = self.implicit_clause_applied(f, pt, ctx)?;
            f = self.with_type_vars(f)?;
        }
        Ok(f)
    }

    /// `f()` if `f` is a primary constructor whose next clause is empty and not implicit.
    fn empty_constructor_clause_applied(&mut self, f: TNodeId) -> Option<TNodeId> {
        let ctor = self.tpd.sym(self.tpd.meth_part(f))?;
        let class = self.u.symbol(ctor).owner.filter(|_| self.u.symbol(ctor).name == nme::CONSTRUCTOR)?;
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let result = self.u.method(info).filter(|m| !m.implicit && m.params.is_empty())?.result;
        if self.primary_ctor(class) != Some(ctor) {
            return None;
        }
        let span = self.tpd.span(f);
        Some(self.build().apply(f, &[], result, span))
    }

    /// Checks `tree`, the partial application of a call whose arguments were lifted into `defs`,
    /// as `f(g())` of `def f(a: A)(b: B)`: it is kept where it is applied further, a function
    /// type is expected or only an implicit or `using` clause follows, and refused otherwise.
    pub fn lifted_partial(&mut self, tree: TNodeId, defs: &[TNodeId], pt: Pt) -> Result<TNodeId, Refusal> {
        let tpe = self.tpd.tpe(tree);
        if defs.is_empty() || self.u.method(tpe).is_none() {
            return Ok(tree);
        }
        if matches!(pt, Pt::Fun(_)) || self.expects_function(pt) {
            return Ok(tree);
        }
        let implicit = self.u.method(tpe).is_some_and(|m| m.implicit);
        if matches!(pt, Pt::PolyFun(_)) || !(implicit || self.takes_using(tree)) {
            return Err(Refusal::gap("lifted call of a curried method"));
        }
        Ok(tree)
    }

    /// Whether `pt` is a `FunctionN` type or a type variable bounded by one, as `Int => S[T]`.
    fn expects_function(&mut self, pt: Pt) -> bool {
        let Pt::Type(p) = pt else { return false };
        let p = self.var_upper(p);
        (0..=MAX_IMPLEMENTED_ARITY).any(|n| self.function_parts(p, n).is_some())
    }

    /// The definitions and the method of `f`, a partial application after its lifted arguments
    /// as `lifted_partial` leaves it, or none and `f`.
    pub fn lifted_fun(&mut self, f: TNodeId) -> (Vec<TNodeId>, TNodeId) {
        match *self.tpd.tree(f) {
            T::Block { stats, expr } if self.u.method(self.tpd.tpe(expr)).is_some() => {
                (self.tpd.items(stats).to_vec(), expr)
            }
            _ => (Vec::new(), f),
        }
    }

    /// Whether the first parameter clause of function `f` is a `using` clause.
    pub fn takes_using(&mut self, f: TNodeId) -> bool {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        self.u.method(info).is_some_and(|m| m.contextual)
    }
}
