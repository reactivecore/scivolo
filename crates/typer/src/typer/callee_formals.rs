// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Choice between a function value's expected parameter type and its callee's (dotty's
//! `knownFormal` and `inferredFromTarget` in `typedFunctionValue`).

use super::Typer;
use tasty::{TypeId, TypeVars};

impl Typer<'_> {
    /// Whether the callee's parameter type may give a parameter of expected type `formal` its
    /// type: none, a wildcard without lower bound, one with a wildcard in it, or one not fully defined.
    pub fn wants_callee_type(&mut self, formal: Option<TypeId>) -> bool {
        formal.is_none_or(|f| {
            self.is_bottom_wildcard(f) || self.has_proto_wildcard(f) || !self.is_fully_defined(f)
        })
    }

    /// The type of a parameter of expected type `formal` and callee parameter type `target`
    /// (dotty's `inferredFromTarget`): `target` fully defined, or `formal` constrained by it and fully
    /// defined; `target` fully defined if `formal` has a wildcard in it; `None` for a known
    /// `formal`, which the parameter takes.
    pub fn callee_formal(&mut self, formal: Option<TypeId>, target: TypeId) -> Option<TypeId> {
        let Some(formal) = formal.filter(|&f| !self.is_bottom_wildcard(f)) else {
            return self.fully_defined(target).ok();
        };
        let wild = self.has_proto_wildcard(formal);
        if !wild && self.is_known_formal(formal) {
            return None;
        }
        self.conforms(formal, target);
        match self.fully_defined(formal) {
            Ok(defined) if !self.has_proto_wildcard(defined) => {
                (self.u.class_symbol(defined) != Some(self.u.defn().nothing)).then_some(defined)
            }
            _ if wild => self.fully_defined(target).ok(),
            _ => None,
        }
    }

    /// Whether each open variable of `formal` has a direction, a lower bound or only contravariant
    /// occurrences (dotty's `knownFormal`, `isFullyDefined` with `ForceDegree.failBottom`).
    fn is_known_formal(&mut self, formal: TypeId) -> bool {
        let formal = self.zonk(formal);
        let variances = self.types().occurrence_variances(formal);
        self.open_vars(formal).into_iter().all(|v| {
            let (lo, _) = self.constraint.bounds(v);
            self.constraint.direction(self.u, v) != 0
                || self.constraint.has_lower_bound(v, lo)
                || variances.get(&v.0).is_some_and(|&x| x < 0)
        })
    }

    fn is_bottom_wildcard(&mut self, formal: TypeId) -> bool {
        let formal = self.zonk(formal);
        let Some((lo, _)) = self.u.bounds(formal) else { return false };
        self.u.class_symbol(lo) == Some(self.u.defn().nothing)
    }
}
