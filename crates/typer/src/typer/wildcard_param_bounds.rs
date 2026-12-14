// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::Typer;
use tasty::approx::{self, Approx};
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId, Universe};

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
    /// another in a contravariant position becomes its lower bound, as `B` in `A <: B => Int` or
    /// in `K[_ <: B]` does, `Nothing & Any`; in an invariant one a wildcard of its bounds, as
    /// `Box[?]` for `A <: Box[B]`, and a type around such a wildcard in an invariant position a
    /// wildcard up to it, as `Box[? <: Box[?]]` for `A <: Box[Box[B]]`.
    pub fn param_info_seen_from_wildcards(
        &mut self,
        p: SymbolId,
        tycon: TypeId,
        params: &[SymbolId],
    ) -> Option<TypeId> {
        self.complete(p);
        let info = self.u.info(p);
        for &q in params {
            if q != p && self.refers_to(info, &[q]) {
                self.complete(q);
            }
        }

        let class = self.u.symbol(p).owner?;
        let empty = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let args = self.u.intern_types(&vec![empty; params.len()]);
        let applied = self.u.intern_type(Type::Applied(tycon, args));
        let seen = self.u.as_seen_from(info, applied, class);
        match approximate(self.u, seen, Seen { applied, params, p }, 1) {
            Approx::Exact(t) => Some(t),
            Approx::Range(..) => None,
        }
    }
}

/// Maps the parameter references in `t`, at variance `v`, as dotty's `AsSeenFromMap` does with a
/// prefix that is not stable.
fn approximate(u: &mut Universe, t: TypeId, seen: Seen<'_>, v: i8) -> Approx {
    match *u.ty(t) {
        Type::Sym(Some(pre), q) if pre == seen.applied && seen.params.contains(&q) => {
            if v > 0 || q == seen.p {
                return Approx::Exact(t);
            }
            expand_param(u, q, seen.applied, v)
        }
        _ => approx::map_over(u, t, v, &mut |u, part, v| approximate(u, part, seen, v)),
    }
}

/// Approximates the reference `applied#q` at variance `v` (≤ 0) by the bounds of `q` as seen from
/// `applied`, an alias where dotty's `argDenot` makes one (dotty's `expandParam` and
/// `expandBounds`).
fn expand_param(u: &mut Universe, q: SymbolId, applied: TypeId, v: i8) -> Approx {
    let Some(class) = u.symbol(q).owner else { return approx::empty(u, v) };
    let info = u.info(q);
    let seen = u.as_seen_from(info, applied, class);
    let Some((lo, hi)) = u.bounds(seen) else { return Approx::Exact(seen) };
    let (nothing, any) = (u.defn().nothing, u.defn().any);
    match u.symbol(q).variance() {
        1.. if u.class_symbol(lo) == Some(nothing) => Approx::Exact(hi),
        ..=-1 if u.class_symbol(hi) == Some(any) => Approx::Exact(lo),
        _ => approx::range(u, Approx::Exact(lo), Approx::Exact(hi), v),
    }
}
