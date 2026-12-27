// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The lambda types of parameter references: `ParamRef.binder`, and the names `show` gives a
//! type's references to parameters of lambda types outside it.

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{Binder, NameId, Type, TypeId};
use typer::inlining::Lambdas;

impl Host {
    /// Finds the lambda type parameter reference `t` refers to (dotty's `ParamRef.binder`): the
    /// one of its binder the macro was given; refused for another.
    pub fn param_binder(&mut self, t: TypeId) -> Fallible<TypeId> {
        let Type::Param(binder, _) = *self.u.ty(t) else {
            return Err(Refusal::gap("ParamRef.binder of another type"));
        };
        self.lambdas.get(&binder).copied().ok_or(Refusal::gap("ParamRef.binder of a lambda type not given"))
    }

    /// Gives type `t` as the macro holds it, recorded as the lambda type of its binder if it is
    /// one: a lambda type with the binder of another the macro holds, such as one a substitution
    /// made, with a binder of its own, as dotty makes one for each lambda type it forms.
    pub fn with_own_binder(&mut self, t: TypeId) -> TypeId {
        let (Type::Method { binder, .. } | Type::Poly { binder, .. } | Type::Lambda { binder, .. }) =
            *self.u.ty(t)
        else {
            return t;
        };
        if let Some(&own) = self.rebound.get(&t) {
            return own;
        }
        match self.lambdas.get(&binder) {
            None => {
                self.lambdas.insert(binder, t);
                return t;
            }
            Some(&held) if held == t => return t,
            Some(_) => {}
        }

        let fresh = self.u.fresh_binder();
        let (Type::Method { params, .. } | Type::Poly { params, .. } | Type::Lambda { params, .. }) =
            *self.u.ty(t)
        else {
            return t;
        };
        let names: Vec<NameId> = self.u.params_of(params).iter().map(|&(n, _)| n).collect();
        let mapped = self.u.map_type(t, &mut |u, x| match *u.ty(x) {
            Type::Param(b, i) if b == binder => Some(u.intern_type(Type::Param(fresh, i))),
            Type::Local(b, n) if b.0 == binder.0 && names.contains(&n) => {
                Some(u.intern_type(Type::Local(fresh, n)))
            }
            _ => None,
        });
        let own = match *self.u.ty(mapped) {
            Type::Method { params, result, implicit, contextual, .. } => {
                Type::Method { binder: fresh, params, result, implicit, contextual }
            }
            Type::Poly { params, result, .. } => Type::Poly { binder: fresh, params, result },
            Type::Lambda { params, result, .. } => Type::Lambda { binder: fresh, params, result },
            _ => return t,
        };
        let own = self.u.intern_type(own);
        self.lambdas.insert(fresh, own);
        self.rebound.insert(t, own);
        self.binder_origins.insert(fresh, binder);
        own
    }

    /// Lists the lambda types the macro was given whose parameters `t`, or the bounds of those
    /// parameters, refer to, as the method type for `U` in the type of `def m[U <: A](u: U)`.
    pub fn outer_lambdas(&mut self, t: TypeId) -> Lambdas {
        let mut found: Lambdas = Vec::new();
        let mut rest = vec![t];
        while let Some(t) = rest.pop() {
            self.u.any_part(t, &mut |u, part| {
                if let Type::Param(b, _) | Type::Local(b, _) = *u.ty(part)
                    && !found.iter().any(|&(x, _)| x == b)
                    && let Some(&lambda) = self.lambdas.get(&b)
                    && let Type::Method { params, .. }
                    | Type::Poly { params, .. }
                    | Type::Lambda { params, .. } = *u.ty(lambda)
                {
                    found.push((b, params));
                    rest.extend(u.params_of(params).iter().map(|&(_, bounds)| bounds));
                }
                false
            });
        }
        found
    }

    /// Lists the binders of the parameter references in `t` whose lambda types the macro was
    /// given, with their parameters' names.
    pub fn outer_param_names(&mut self, t: TypeId) -> Vec<(Binder, Vec<NameId>)> {
        let mut binders = Vec::new();
        self.u.any_part(t, &mut |u, part| {
            if let Type::Param(b, _) = *u.ty(part)
                && !binders.contains(&b)
            {
                binders.push(b);
            }
            false
        });
        let lambda_names = |h: &Host, b| {
            let lambda = *h.lambdas.get(&b)?;
            let (Type::Method { params, .. } | Type::Poly { params, .. } | Type::Lambda { params, .. }) =
                *h.u.ty(lambda)
            else {
                return None;
            };
            Some((b, h.u.params_of(params).iter().map(|&(n, _)| n).collect()))
        };
        binders.into_iter().filter_map(|b| lambda_names(self, b)).collect()
    }
}
