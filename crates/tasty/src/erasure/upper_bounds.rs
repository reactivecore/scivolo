// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! A method type's parameter and result types with its type parameters replaced by their upper
//! bounds, before erasure.

use crate::types::{Type, TypeId};
use crate::{Binder, Universe};

impl Universe {
    /// `t` with its type parameters replaced by their upper bounds, given the bounds of the
    /// parameters of each polymorphic type; within `t` and those bounds, only those bounded by a
    /// class, also through other parameters, or by a type lambda, whose application is reduced
    /// until its constructor is no such parameter; one whose bound fits no JVM array but erases to
    /// a class other than `Object` (`T <: Nothing | Int`) by its bounds, which keep an array of it
    /// generic (dotty's `isGenericArrayElement`), as is such an application whose reduction fits no
    /// JVM array (`F[Int]` of `F[_]`); under Scala 2 erasure, also each parameter that
    /// is a part of an intersection (`C & SeqOps[A, CC, C]`), as Scala 2 erases such a part by its
    /// bound; an intersection bound (`C <: A & B` in `C & D`) stays one part of the outer
    /// intersection, as the bounds of `C`; a match type is reduced with its parameters abstract,
    /// and kept if it does not reduce.
    pub fn upper_bound(&mut self, t: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> TypeId {
        self.upper_bound_except(t, bounds, &[])
    }

    /// `upper_bound` that does not replace the parameters in `reduced` nor reduce their applications.
    fn upper_bound_except(
        &mut self,
        t: TypeId,
        bounds: &[(Binder, Vec<TypeId>)],
        reduced: &[(Binder, u32)],
    ) -> TypeId {
        let mut t = self.map_type(t, &mut |u, x| {
            if u.is_match_type(x) {
                let m = u.dealias(x);
                return Some(match u.try_normalize(m) {
                    Some(r) => u.upper_bound_except(r, bounds, reduced),
                    None => x,
                });
            }
            u.upper_bound_part(x, bounds, reduced)
        });
        while let Some((b, i)) = self.param_ref(t) {
            let Some(bound) = param_bound(self, bounds, (b, i)) else { break };
            t = self.bounds(bound).map_or(bound, |(_, hi)| hi);
        }
        t
    }

    /// The replacement of part `x` of a type by `upper_bound_except`, other than a match type's.
    fn upper_bound_part(
        &mut self,
        x: TypeId,
        bounds: &[(Binder, Vec<TypeId>)],
        reduced: &[(Binder, u32)],
    ) -> Option<TypeId> {
        let u = self;
        match *u.ty(x) {
            Type::Param(b, i) if !reduced.contains(&(b, i)) => {
                let param_bounds = param_bound(u, bounds, (b, i))?;
                let (lo, hi) = u.bounds(param_bounds)?;
                let seen = [reduced, &[(b, i)]].concat();
                let hi = u.upper_bound_except(hi, bounds, &seen);
                let hi = u.bounds(hi).map_or(hi, |(_, hi)| hi);
                let bounded = u.intern_type(Type::Bounds(lo, hi));
                if !u.is_generic(bounded) {
                    return Some(hi);
                }
                (u.erase(hi) != super::object()).then_some(bounded)
            }
            Type::Applied(..) => {
                let (mut applied, mut seen) = (x, reduced.to_vec());
                while let Type::Applied(tycon, args) = *u.ty(applied)
                    && let Some((b, i)) = u.param_ref(tycon)
                    && !seen.contains(&(b, i))
                    && let Some(bound) = param_bound(u, bounds, (b, i))
                    && let Some((_, hi)) = u.bounds(bound)
                    && let Some((binder, names, result)) =
                        u.lambda(hi).map(|l| (l.binder, l.names(), l.result))
                {
                    seen.push((b, i));
                    let args = u.types_of(args).to_vec();
                    applied = u.subst(result, binder, &names, &args);
                }
                if applied == x {
                    return None;
                }

                let hi = u.upper_bound_except(applied, bounds, &seen);
                let hi = u.bounds(hi).map_or(hi, |(_, hi)| hi);
                let bounded = u.intern_type(Type::Bounds(crate::NOTHING, hi));
                Some(if u.is_generic(bounded) { bounded } else { hi })
            }
            Type::And(l, r) if u.scala2_erasure() => {
                let l = u.scala2_intersection_part(l, bounds, reduced);
                let r = u.scala2_intersection_part(r, bounds, reduced);
                Some(u.intern_type(Type::And(l, r)))
            }
            _ => None,
        }
    }

    /// Whether `t` is or dealiases to a match type.
    fn is_match_type(&mut self, t: TypeId) -> bool {
        if !matches!(self.ty(t), Type::Applied(..) | Type::Match { .. }) {
            return false;
        }
        let d = self.dealias(t);
        matches!(self.ty(d), Type::Match { .. })
    }

    /// Part `p` of an intersection under Scala 2 erasure: a type parameter by its upper bound, an
    /// intersection bound kept as the parameter's bounds, which `flatten` does not split; for a
    /// method of a Scala 2 pickle, each parameter `V` and application `F[V]` of one as the bounds
    /// from the parameter itself to its upper bound, so that two parameters stay distinct.
    fn scala2_intersection_part(
        &mut self,
        p: TypeId,
        bounds: &[(Binder, Vec<TypeId>)],
        reduced: &[(Binder, u32)],
    ) -> TypeId {
        let head = self.applied(p).map_or(p, |(tycon, _)| tycon);
        if self.modes.erasure == crate::SourceLanguage::Scala2Pickle && self.param_ref(head).is_some() {
            let hi = self.upper_bound_except(p, bounds, reduced);
            let hi = self.bounds(hi).map_or(hi, |(_, hi)| hi);
            return self.intern_type(Type::Bounds(head, hi));
        }

        let param = self.param_ref(p).filter(|r| !reduced.contains(r));
        let Some(((b, i), param_bounds)) = param.and_then(|r| Some((r, param_bound(self, bounds, r)?)))
        else {
            return self.upper_bound_except(p, bounds, reduced);
        };

        let lo_hi = self.bounds(param_bounds);
        let hi = lo_hi.map_or(param_bounds, |(_, hi)| hi);
        let hi = self.upper_bound_except(hi, bounds, &[reduced, &[(b, i)]].concat());
        let dealiased = self.dealias(hi);
        match (lo_hi, self.ty(dealiased)) {
            (Some((lo, _)), Type::And(..)) => self.intern_type(Type::Bounds(lo, hi)),
            _ => hi,
        }
    }
}

/// The bounds of parameter `i` of `binder` among `bounds`, higher-kinded bounds read from TASTy
/// (`[X] =>> >: L <: H`) as `lambda_bounds` gives them.
fn param_bound(
    u: &mut Universe,
    bounds: &[(Binder, Vec<TypeId>)],
    (binder, i): (Binder, u32),
) -> Option<TypeId> {
    let bound = *bounds.iter().find(|(b, _)| *b == binder)?.1.get(i as usize)?;
    Some(u.lambda_bounds(bound))
}
