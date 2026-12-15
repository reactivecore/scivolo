// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The lambda types of parameter references: `ParamRef.binder`, and the names `show` gives a
//! type's references to parameters of lambda types outside it.

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{Binder, NameId, Type, TypeId};

impl Host {
    /// Finds the lambda type parameter reference `t` refers to (dotty's `ParamRef.binder`): the
    /// last one of its binder the macro was given; refused for another.
    pub fn param_binder(&mut self, t: TypeId) -> Fallible<TypeId> {
        let Type::Param(binder, _) = *self.u.ty(t) else {
            return Err(Refusal::gap("ParamRef.binder of another type"));
        };
        self.lambdas.get(&binder).copied().ok_or(Refusal::gap("ParamRef.binder of a lambda type not given"))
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
