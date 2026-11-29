// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type lambdas applied to wildcards (dotty's `appliedTo` with its `Reducer`).

use super::Universe;
use crate::{Type, TypeId};

impl Universe {
    /// Tells whether type lambda `lambda` reduces when applied to wildcards: each of its
    /// parameters occurs in its body only as an argument of an applied type, as `X` in
    /// `[X] =>> List[X]` (dotty's `Reducer` with `allReplaced`).
    pub fn reduces_with_wildcards(&mut self, lambda: TypeId) -> bool {
        let Some(l) = self.lambda(lambda) else { return false };
        let (binder, result, names) = (l.binder, l.result, l.names());
        let is_param = |u: &Universe, t: TypeId| match *u.ty(t) {
            Type::Param(b, _) => b == binder,
            Type::Local(b, n) => b.0 == binder.0 && names.contains(&n),
            _ => false,
        };
        let mut total = 0;
        self.map_type(result, &mut |u, part| {
            total += usize::from(is_param(u, part));
            None
        });
        as_args(self, result, &is_param) == Some(total)
    }

    /// Applies type lambda `tycon` to `args`, some of them wildcards, reduced (dotty's
    /// `appliedTo`); `None` if it does not reduce or gives a type constructor other than a class
    /// applied to a wildcard (dotty's `isUnreducibleWild`).
    pub fn wildcard_applied(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        if !self.reduces_with_wildcards(tycon) {
            return None;
        }
        let applied = self.intern_applied(tycon, args);
        let reduced = self.beta_reduced(applied);
        (!self.is_unreducible_wild(reduced)).then_some(reduced)
    }
}

/// How many of the parts `is_param` accepts occur in `t` as arguments of applied types, through
/// applications, intersections, unions and annotations; `None` if one occurs elsewhere first.
fn as_args(u: &Universe, t: TypeId, is_param: &dyn Fn(&Universe, TypeId) -> bool) -> Option<usize> {
    if is_param(u, t) {
        return None;
    }
    match *u.ty(t) {
        Type::Applied(tycon, args) => {
            let mut n = as_args(u, tycon, is_param)?;
            for &a in u.types_of(args) {
                n += if is_param(u, a) { 1 } else { as_args(u, a, is_param)? };
            }
            Some(n)
        }
        Type::And(a, b) | Type::Or(a, b, _) => Some(as_args(u, a, is_param)? + as_args(u, b, is_param)?),
        Type::Annotated(a, _) => as_args(u, a, is_param),
        Type::Refined(parent, _, info) => {
            let n = as_args(u, parent, is_param)?;
            Some(n + usize::from(u.type_alias(info).is_some_and(|a| is_param(u, a))))
        }
        _ => Some(0),
    }
}
