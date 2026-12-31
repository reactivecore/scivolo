// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! The type variables of an application instantiated before its implicit arguments are searched
//! (dotty's `tvarsInParams` and `instantiateSelected`), and those of a closure's result whose
//! bounds mention its parameters (`instantiateDependent`).

use super::avoid::Avoid;
use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Instantiates the type variables other than locked ones that type applications in `tree`'s
    /// prefixes bind and the parameters of its applications mention, where they occur in
    /// `params` or in the instances of those instantiated (`Inv[X]` of `T` in `sh(new Inv(1))` of
    /// `def sh[T](t: T)(using Show[T])`): minimized if they have a lower bound, else maximized if
    /// they have an upper bound.
    pub fn instantiate_param_vars(&mut self, tree: TNodeId, params: &[TypeId]) -> Result<(), Refusal> {
        let mut bound = Vec::new();
        self.bound_vars(tree, &mut bound);
        let mut selected = Vec::new();
        self.occurring_vars(tree, bound, &mut selected);
        self.instantiate_vars_in(&selected, params)
    }

    /// Instantiates variables `selected` where they occur in `params` or in the instances of those
    /// instantiated, as `instantiate_param_vars` does.
    pub fn instantiate_vars_in(&mut self, selected: &[VarId], params: &[TypeId]) -> Result<(), Refusal> {
        for &p in params {
            while self.instantiate_selected(p, selected)? {}
        }
        Ok(())
    }

    /// Instantiates the type variables in `result`, the expected result of a closure, whose
    /// bounds mention the closure's parameters `params`, after avoiding them in those bounds, as
    /// `instantiate_param_vars` does (dotty's `instantiateDependent` when the closure's method gets
    /// its signature): `R >: x.A` of `g(c)(x => (x.a: x.A), y => "s")` with `x: D & c.type`
    /// becomes `R := Int & M`. Refuses a bound that cannot do without them.
    pub fn instantiate_dependent(&mut self, result: TypeId, params: &[SymbolId]) -> Result<(), Refusal> {
        let dependent: Vec<VarId> = (self.open_vars(result).into_iter())
            .filter(|&v| self.constraint.avoided_one_of(v, params) || self.own_bounds_refer_to(v, params))
            .collect();
        if self.types().var_bounds_escape(result, params) {
            return Err(Refusal::gap("local type escaping through a type variable"));
        }
        while self.instantiate_selected(result, &dependent)? {}
        Ok(())
    }

    /// Whether the bounds of `v` mention one of `params`, an open variable in them by its
    /// declared bounds only (dotty's `namedPartsWith` on `TypeComparer.bounds`), and a lower
    /// bound only where its avoidance does not absorb it under untrusted bounds (dotty's
    /// `lo | bound` with the body's avoided type in `valOrDefDefSig`): `C >: Some[Raw[body.R]]`
    /// becomes `C >: Some[Raw[?]]`, not dependent.
    fn own_bounds_refer_to(&mut self, v: VarId, params: &[SymbolId]) -> bool {
        let (lo, hi) = self.constraint.bounds(v);
        let (lo, hi) = (self.zonk(lo), self.zonk(hi));
        if self.types().refers_to_unannotated(hi, params) {
            return true;
        }
        if !self.types().refers_to_unannotated(lo, params) {
            return false;
        }
        let Some(avoided) = Avoid::new(params, &[]).run(self, lo, 1) else { return true };
        let avoided = avoided.hi();
        !self.u.is_subtype_untrusted_in(lo, avoided, &mut self.constraint)
    }

    /// Instantiates the variables of `selected` that occur in `p` as `instantiate_param_vars`
    /// does; whether it instantiated one.
    fn instantiate_selected(&mut self, p: TypeId, selected: &[VarId]) -> Result<bool, Refusal> {
        let mut instantiated = false;
        for v in self.open_vars(p) {
            if !selected.contains(&v) || self.constraint.instance(v).is_some() {
                continue;
            }
            let (lo, hi) = self.constraint.bounds(v);
            let (lo, hi) = (self.zonk(lo), self.zonk(hi));
            let direction = self.constraint.direction(self.u, v);
            if direction <= 0 && self.constraint.has_lower_bound_below(self.u, v, lo) {
                self.instantiate_var(v, true)?;
            } else if direction >= 0 && !self.is_no_upper_bound(hi) && self.u.var(hi).is_none() {
                self.instantiate_var(v, false)?;
            }
            instantiated |= self.constraint.instance(v).is_some();
        }
        Ok(instantiated)
    }

    /// Whether `t` is `Any`, a type lambda with that result, or `AnyKind`.
    fn is_no_upper_bound(&mut self, t: TypeId) -> bool {
        let any_kind = self.u.defn().any_kind;
        self.types().is_top_of_some_kind(t) || self.u.class_symbol(t) == Some(any_kind)
    }

    /// The type variables inferred type arguments in `tree`'s prefixes bind.
    fn bound_vars(&mut self, tree: TNodeId, acc: &mut Vec<VarId>) {
        match *self.tpd.tree(tree) {
            T::Apply { fun, args } => {
                for a in self.tpd.items(args).to_vec() {
                    self.bound_vars(a, acc);
                }
                self.bound_vars(fun, acc);
            }
            T::TypeApply { fun, args } => {
                for a in self.tpd.items(args).to_vec() {
                    let tpe = self.zonk(self.tpd.tpe(a));
                    if matches!(self.tpd.tree(a), T::TypeTree { inferred: true })
                        && let Some(v) = self.u.var(tpe)
                        && v.0 as usize >= self.locked_vars
                    {
                        acc.push(v);
                    }
                }
                self.bound_vars(fun, acc);
            }
            T::Select { qualifier, .. } => self.bound_vars(qualifier, acc),
            T::Block { expr, .. } => self.bound_vars(expr, acc),
            _ => {}
        }
    }

    /// The variables of `to_test` that occur in the parameter types of an application in
    /// `tree`'s prefixes, added to `acc`.
    fn occurring_vars(&mut self, tree: TNodeId, to_test: Vec<VarId>, acc: &mut Vec<VarId>) {
        if to_test.is_empty() {
            return;
        }
        match *self.tpd.tree(tree) {
            T::Apply { fun, args } => {
                let mut in_args = Vec::new();
                for a in self.tpd.items(args).to_vec() {
                    self.occurring_vars(a, to_test.clone(), &mut in_args);
                }
                let mut rest: Vec<VarId> = to_test.into_iter().filter(|v| !in_args.contains(v)).collect();
                let fun_tpe = self.tpd.tpe(fun);
                let info = self.method_info(fun_tpe).unwrap_or(fun_tpe);
                if let Some(params) = self.u.method(info).map(|m| m.param_types()) {
                    let mentioned: Vec<VarId> = params.iter().flat_map(|&p| self.open_vars(p)).collect();
                    acc.extend(rest.iter().filter(|v| mentioned.contains(v)));
                    rest.retain(|v| !mentioned.contains(v));
                }
                acc.extend(in_args);
                self.occurring_vars(fun, rest, acc);
            }
            T::TypeApply { fun, .. } => self.occurring_vars(fun, to_test, acc),
            T::Select { qualifier, .. } => self.occurring_vars(qualifier, to_test, acc),
            T::Block { expr, .. } => self.occurring_vars(expr, to_test, acc),
            _ => {}
        }
    }
}
