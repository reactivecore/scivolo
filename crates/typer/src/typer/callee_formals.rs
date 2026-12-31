// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Choice between a function value's expected parameter type and its callee's (dotty's
//! `knownFormal` and `inferredFromTarget` in `typedFunctionValue`).

use super::Typer;
use super::typed_callees::CalleeParam;
use tasty::{NOTHING, Type, TypeId, TypeVars, Universe, VarId};

impl Typer<'_> {
    /// Determines whether the callee's parameter type may give a parameter of expected type
    /// `formal` its type: no `formal`, a wildcard without lower bound, one with a wildcard in it,
    /// or one with an open variable without a direction (dotty's `knownFormal` negated).
    pub fn wants_callee_type(&mut self, formal: Option<TypeId>) -> bool {
        formal.is_none_or(|f| {
            self.is_bottom_wildcard(f) || self.has_proto_wildcard(f) || self.is_undetermined(f)
        })
    }

    /// Determines the type of a parameter whose expected type `formal` wants the callee's
    /// (`wants_callee_type`), `target`, the type of `param` (dotty's `inferredFromTarget`): `target` fully
    /// defined, or `formal` constrained by it and fully defined, unconstrained if it has a lower bound and
    /// `param` is repeated, as no `List[T]` is an `A*`; `target` fully defined if `formal` has a
    /// wildcard in it. Variables below one of `target` become that one (`unify_vars_below`).
    pub fn callee_formal(&mut self, formal: Option<TypeId>, param: CalleeParam) -> Option<TypeId> {
        let target = param.tpe;
        self.unify_vars_below(target);
        let Some(formal) = formal.filter(|&f| !self.is_bottom_wildcard(f)) else {
            return self.fully_defined(target).ok();
        };
        let wild = self.has_proto_wildcard(formal);
        if !param.repeated || !self.has_lower_bound(formal) {
            self.conforms(formal, target);
        }
        match self.fully_defined(formal) {
            Ok(defined) if !self.has_proto_wildcard(defined) => {
                (self.u.class_symbol(defined) != Some(self.u.defn().nothing)).then_some(defined)
            }
            _ if wild => self.fully_defined(target).ok(),
            _ => None,
        }
    }

    /// Makes each open variable of `t` one with the variables it bounds from above, as `A` with `B`
    /// for `x` in `x => f(x, 5)` and `def f[A, B <: A](a: A, b: B)` (dotty instantiates `A` from
    /// below, to `B`, as `instDirection` counts `B` as its lower bound); not with its declared
    /// lower bound, as `B` of `def f[B, A >: B]`.
    fn unify_vars_below(&mut self, t: TypeId) {
        while let Some((v, w)) = self.var_below(t) {
            let (above, below) = (self.u.intern_type(Type::Var(v)), self.u.intern_type(Type::Var(w)));
            if !self.conforms(above, below) || self.zonk(above) != self.zonk(below) {
                return;
            }
        }
    }

    /// Finds an open variable of `t` and one it bounds from above but not by its own declaration,
    /// whose upper bound then names it and not a variable instantiated to it, as `unify` needs.
    fn var_below(&mut self, t: TypeId) -> Option<(VarId, VarId)> {
        for v in self.open_vars(t) {
            let declared = self.constraint.declared_lower(v);
            let declared = self.zonk(declared);
            let pending: Vec<VarId> = self.constraint.pending_from(0).collect();
            for w in pending {
                let (_, hi) = self.constraint.bounds(w);
                let hi = self.zonk(hi);
                if w != v && self.u.var(declared) != Some(w) && is_and_part(self.u, hi, v) {
                    self.constraint.resolve_upper(w, hi);
                    return Some((v, w));
                }
            }
        }
        None
    }

    /// Checks whether `formal` is a type or a variable with a lower bound other than `Nothing`.
    fn has_lower_bound(&mut self, formal: TypeId) -> bool {
        let var = self.zonk(formal);
        self.u.var(var).map_or(var, |v| self.constraint.bounds(v).0) != NOTHING
    }

    fn is_bottom_wildcard(&mut self, formal: TypeId) -> bool {
        let formal = self.zonk(formal);
        let Some((lo, _)) = self.u.bounds(formal) else { return false };
        self.u.class_symbol(lo) == Some(self.u.defn().nothing)
    }
}

/// Whether variable `v` is `t` or a part of the intersection `t`.
fn is_and_part(u: &Universe, t: TypeId, v: VarId) -> bool {
    match *u.ty(t) {
        Type::And(a, b) => is_and_part(u, a, v) || is_and_part(u, b, v),
        _ => u.var(t) == Some(v),
    }
}
