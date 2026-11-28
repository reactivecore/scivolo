// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::Typer;
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId};

/// A type or, for a parameter reference in an invariant position, the range of types it stands
/// for (dotty's `Range` of `ApproximatingTypeMap`).
enum Approx {
    Type(TypeId),
    Range(TypeId, TypeId),
}

impl Approx {
    /// Gives the lower limit of the range, or the type.
    fn lower(&self) -> TypeId {
        match *self {
            Approx::Type(t) | Approx::Range(t, _) => t,
        }
    }

    /// Gives the upper limit of the range, or the type.
    fn upper(&self) -> TypeId {
        match *self {
            Approx::Type(t) | Approx::Range(_, t) => t,
        }
    }
}

/// The class type `applied` to wildcards, its parameters `params`, and the parameter `p` whose
/// bounds are mapped.
#[derive(Clone, Copy)]
struct Seen<'a> {
    applied: TypeId,
    params: &'a [SymbolId],
    p: SymbolId,
}

impl Typer<'_> {
    /// Determines the bounds of class type parameter `p`, one of `params`, as seen from class
    /// type `tycon` applied to wildcards (dotty's `paramInfoAsSeenFrom` of `tparamBounds`).
    /// A reference to `p` itself, F-bounded as in `T <: Ord[T]`, or to another parameter in a
    /// covariant position, as `B` in `A <: List[B]`, is its selection on that type, `C[?]#B`;
    /// another in a contravariant position becomes its lower bound, as `B` in `A <: B => Int`
    /// does, `Nothing & Any`; in an invariant one a wildcard of its bounds, as `Box[?]` for
    /// `A <: Box[B]`, and a type around such a wildcard in an invariant position a wildcard up to
    /// it, as `Box[? <: Box[?]]` for `A <: Box[Box[B]]`. Refuses (`None`) such ranges in wildcards
    /// of contra- or invariant positions, intersections and unions, and references in types other than
    /// applied class types, intersections, unions and bounds.
    pub fn param_info_seen_from_wildcards(
        &mut self,
        p: SymbolId,
        tycon: TypeId,
        params: &[SymbolId],
    ) -> Option<TypeId> {
        self.complete(p);
        let info = self.u.info(p);
        let class = self.u.symbol(p).owner?;
        let empty = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let args = self.u.intern_types(&vec![empty; params.len()]);
        let applied = self.u.intern_type(Type::Applied(tycon, args));
        let seen = self.u.as_seen_from(info, applied, class);
        match self.approximate(seen, Seen { applied, params, p }, 1)? {
            Approx::Type(t) => Some(t),
            Approx::Range(..) => None,
        }
    }

    /// Maps the parameter references in `t`, at variance `variance`, as dotty's `AsSeenFromMap`
    /// does with a prefix that is not stable.
    fn approximate(&mut self, t: TypeId, seen: Seen<'_>, variance: i32) -> Option<Approx> {
        if !self.refers_to(t, seen.params) {
            return Some(Approx::Type(t));
        }
        let ty = |t: &mut Self, x, v| match t.approximate(x, seen, v)? {
            Approx::Type(x) => Some(x),
            Approx::Range(..) => None,
        };
        let mapped = match *self.u.ty(t) {
            Type::Sym(Some(pre), q) if pre == seen.applied && seen.params.contains(&q) => {
                if variance > 0 || q == seen.p {
                    return Some(Approx::Type(t));
                }
                return self.expand_param(q, seen.applied, variance);
            }
            Type::Bounds(lo, hi) => {
                let (lo, hi) =
                    (self.approximate(lo, seen, -variance)?, self.approximate(hi, seen, variance)?);
                match (lo, hi) {
                    (Approx::Type(lo), Approx::Type(hi)) => Type::Bounds(lo, hi),
                    (lo, hi) if variance > 0 => Type::Bounds(lo.lower(), hi.upper()),
                    _ => return None,
                }
            }
            Type::And(a, b) => Type::And(ty(self, a, variance)?, ty(self, b, variance)?),
            Type::Or(a, b, soft) => Type::Or(ty(self, a, variance)?, ty(self, b, variance)?, soft),
            Type::Applied(tycon, args) => return self.approximate_applied(tycon, args, seen, variance),
            _ => return None,
        };
        Some(Approx::Type(self.u.intern_type(mapped)))
    }

    /// Maps the arguments `args` of class type constructor `tycon` at variance `variance`, a
    /// wildcard at `variance` itself and another at its parameter's variance times it; with
    /// ranges among them, as covariant a wildcard for each, else the range their co- and
    /// contravariant limits span, else up to the type with wildcards (dotty's
    /// `ApproximatingTypeMap.derivedAppliedType`).
    fn approximate_applied(
        &mut self,
        tycon: TypeId,
        args: tasty::TypeList,
        seen: Seen<'_>,
        variance: i32,
    ) -> Option<Approx> {
        let c = self.u.class_symbol(tycon)?;
        let tparams = self.u.type_params(c);
        let mut mapped = Vec::new();
        for (i, a) in self.u.types_of(args).to_vec().into_iter().enumerate() {
            let v = tparams.get(i).map_or(0, |&q| self.u.symbol(q).variance());
            let at = if matches!(*self.u.ty(a), Type::Bounds(..)) { variance } else { variance * v };
            mapped.push((self.approximate(a, seen, at)?, v));
        }

        let applied = |t: &mut Self, f: &dyn Fn(&mut Self, &Approx, i32) -> TypeId| {
            let args: Vec<TypeId> = mapped.iter().map(|(a, v)| f(t, a, *v)).collect();
            let args = t.u.intern_types(&args);
            t.u.intern_type(Type::Applied(tycon, args))
        };
        let wildcards = |t: &mut Self, a: &Approx, _| match *a {
            Approx::Type(a) => a,
            Approx::Range(lo, hi) => t.u.intern_type(Type::Bounds(lo, hi)),
        };
        if mapped.iter().all(|(a, _)| matches!(a, Approx::Type(_))) || variance > 0 {
            return Some(Approx::Type(applied(self, &wildcards)));
        }
        if mapped.iter().all(|(a, v)| matches!(a, Approx::Type(_)) || *v != 0) {
            let lo = applied(self, &|_, a, v| if v > 0 { a.lower() } else { a.upper() });
            let hi = applied(self, &|_, a, v| if v > 0 { a.upper() } else { a.lower() });
            return Some(self.range(lo, hi, variance));
        }
        let hi = applied(self, &wildcards);
        Some(self.range(NOTHING, hi, variance))
    }

    /// Approximates the reference `applied#q` at variance `variance` (≤ 0) by the bounds of `q`
    /// as seen from `applied`, an alias where dotty's `argDenot` makes one (dotty's
    /// `expandParam` and `expandBounds`).
    fn expand_param(&mut self, q: SymbolId, applied: TypeId, variance: i32) -> Option<Approx> {
        self.complete(q);
        let class = self.u.symbol(q).owner?;
        let info = self.u.info(q);
        let seen = self.u.as_seen_from(info, applied, class);
        let (lo, hi) = self.u.bounds(seen)?;
        let b = self.u.defn();
        let is = |t: &mut Self, x, c| t.u.class_symbol(x) == Some(c);
        let alias = match self.u.symbol(q).variance() {
            v if v > 0 && is(self, lo, b.nothing) => Some(hi),
            v if v < 0 && is(self, hi, b.any) => Some(lo),
            _ => None,
        };
        if let Some(a) = alias {
            return Some(Approx::Type(a));
        }
        if matches!(*self.u.ty(hi), Type::Lambda { .. }) {
            return None;
        }
        Some(self.range(lo, hi, variance))
    }

    /// Approximates the types from `lo` to `hi` at variance `variance`: `hi` if covariant, `lo`
    /// if contravariant, `Nothing & hi` for the `Nothing` of empty bounds (not an alias or a
    /// written `Nothing`), else the range (dotty's `ApproximatingTypeMap.range`).
    fn range(&mut self, lo: TypeId, hi: TypeId, variance: i32) -> Approx {
        match variance {
            v if v > 0 => Approx::Type(hi),
            0 if lo == hi => Approx::Type(lo),
            0 => Approx::Range(lo, hi),
            _ if lo == NOTHING => Approx::Type(self.u.intern_type(Type::And(lo, hi))),
            _ => Approx::Type(lo),
        }
    }
}
