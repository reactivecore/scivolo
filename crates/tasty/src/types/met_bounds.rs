// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The bounds of a type member met with those of the members overriding it.

use super::{Type, TypeId};
use crate::{ANY, Kind, NOTHING, SymbolId, Universe};

impl Universe {
    /// Intersects the bounds of abstract type member `s` and of the abstract types overriding
    /// it in the class of `prefix`, seen from `prefix` (dotty's `Denotation.meet` of the
    /// members named alike): `Lambda` as the upper bound of `binder`'s type `BT` in
    /// `class ParamRef extends BoundType { type BT <: Lambda }`, `CharSequence & Comparable[String]`
    /// for `T` in `abstract class E extends B with C` of a `B` with `type T <: CharSequence` and
    /// a `C` with `type T <: Comparable[String]`; `Int | String .. Int & String` for `T` of
    /// `B & C` with `type T = Int` in `B` and `type T = String` in `C`. `None` without an
    /// overrider, if one is an alias or a class and `overriding_alias` gives it, or for an alias
    /// `s` among abstract ones, as `type C = D` of `A` in `B with A` of a `B` with `type C`.
    pub fn overriding_bounds(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let overriders = self.overriders(prefix, s);
        let aliases = self.part_aliases(prefix, s);
        let kept_alias = aliases.is_empty() && self.alias_of(s).is_some();
        if overriders.is_empty() || aliases.len() == 1 || kept_alias {
            return None;
        }
        let mut met = self.symbol(s).owner.and_then(|base| self.bounds_seen_from(s, base, prefix));
        let abstract_bounds = overriders.into_iter().map(|(m, owner)| match self.symbol(m).kind {
            Kind::Type => self.bounds_seen_from(m, owner, prefix),
            _ => None,
        });
        let abstract_bounds: Vec<Option<(TypeId, TypeId)>> = abstract_bounds.collect();
        let points = aliases.iter().map(|&a| Some((a, a)));
        let conflicting = !aliases.is_empty();
        for bounds in abstract_bounds.into_iter().chain(points) {
            let Some((lo, hi)) = bounds else {
                match conflicting {
                    true => continue,
                    false => return None,
                }
            };
            met = Some(match met {
                Some((lo2, hi2)) => {
                    (self.met_side(lo2, lo, NOTHING, false), self.met_side(hi2, hi, ANY, true))
                }
                None => (lo, hi),
            });
        }
        let (lo, hi) = met?;
        Some(self.intern_type(Type::Bounds(lo, hi)))
    }

    /// Joins bounds `a` and `b`: their `glb` if `and`, as `CharSequence` of `AnyRef` and
    /// `CharSequence`, built as `a & b` over the parameters of type lambdas inside another such
    /// `glb`; else `a | b`; one of them if they are equal or the other is `trivial`.
    fn met_side(&mut self, a: TypeId, b: TypeId, trivial: TypeId, and: bool) -> TypeId {
        match () {
            _ if a == b || b == trivial => a,
            _ if a == trivial => b,
            _ if and && !self.budgets.meeting_bounds => {
                self.budgets.meeting_bounds = true;
                let met = self.glb(a, b);
                self.budgets.meeting_bounds = false;
                met
            }
            _ if and => self.and_type(a, b),
            _ => self.intern_type(Type::Or(a, b, false)),
        }
    }

    /// The bounds of abstract type member `m` of class `owner`, seen from `prefix`; of a
    /// higher-kinded one bounded as `[X] =>> >: L <: H`, the type lambdas `[X] =>> L` and
    /// `[X] =>> H`; of an opaque type read from TASTy its bounds, `Nothing .. Int` for
    /// `opaque type T <: Int = Int`.
    fn bounds_seen_from(&mut self, m: SymbolId, owner: SymbolId, prefix: TypeId) -> Option<(TypeId, TypeId)> {
        let info = if self.is_hidden_opaque(m) {
            let (lo, hi) = self.opaque_bounds(m).unwrap_or((NOTHING, ANY));
            self.intern_type(Type::Bounds(lo, hi))
        } else {
            self.info(m)
        };
        let higher_kinded =
            |u: &Self, t| matches!(*u.ty(t), Type::Lambda { result, .. } if u.bounds(result).is_some());
        if !matches!(self.ty(info), Type::Bounds(..)) && !higher_kinded(self, info) {
            return None;
        }
        let seen = self.as_seen_from(info, prefix, owner);
        match *self.ty(seen) {
            Type::Bounds(lo, hi) => Some((lo, hi)),
            Type::Lambda { binder, params, result } => {
                let (lo, hi) = self.bounds(result)?;
                let lo = self.intern_type(Type::Lambda { binder, params, result: lo });
                Some((lo, self.intern_type(Type::Lambda { binder, params, result: hi })))
            }
            _ => None,
        }
    }
}
