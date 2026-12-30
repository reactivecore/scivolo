// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Substituters.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Skolems of unions: their parts joined, and those whose parts became equal, as `(?1 : W[T] | W[T])` for the argument
//! `if c then of(1) else of(2)`.

use super::Typer;
use tasty::{Type, TypeId, Universe};

impl Typer<'_> {
    /// Constrains the type variables of each union that `t` selects a member on through a skolem
    /// so that its parts join, as `T1` and `T2` for `d(if c then of(1) else of(2))` with
    /// `def of[T](t: T): S { type St = T }` and `def d(s: S)(using N[s.St])` (dotty's
    /// `withPrefix`, which looks the member up by `ClassDenotation.findMember`).
    pub fn join_selected_unions(&mut self, t: TypeId) {
        let mut unions = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            let pre = u.type_ref(part).map(|(pre, _)| pre).or_else(|| u.sym_ref(part)?.0);
            if let Some(Type::Skolem(_, on)) = pre.map(|pre| *u.ty(pre))
                && matches!(u.ty(on), Type::Or(..))
                && !unions.contains(&on)
            {
                unions.push(on);
            }
        });
        for union in unions.into_iter().filter(|&on| self.u.has_var(on)).collect::<Vec<_>>() {
            // The join itself is not used, only what it constrains.
            let _ = self.widen_union(union);
        }
    }

    /// Replaces the skolems of unions with equal parts in result `t` and in `singletons`, which
    /// were substituted in it, by those of the joined unions, but the one of the last argument
    /// unless `t` is a method type (dotty's `safeSubstParams`, which substitutes one parameter
    /// after the other and so maps the skolems of those before).
    pub fn joined_but_last(&mut self, t: TypeId, mut singletons: Vec<TypeId>) -> (TypeId, Vec<TypeId>) {
        let kept = usize::from(!matches!(self.u.ty(t), Type::Method { .. }));
        let joining = singletons.len().saturating_sub(kept);
        let mut joined = Vec::new();
        for s in &mut singletons[..joining] {
            let old = self.zonk(*s);
            let new = joined_skolems(self.u, old);
            if new != old {
                joined.push((old, new));
                *s = new;
            }
        }
        if joined.is_empty() {
            return (t, singletons);
        }
        let zonked = self.zonk(t);
        let replaced = self.u.map_type(zonked, &mut |_, part| {
            joined.iter().find(|&&(old, _)| old == part).map(|&(_, new)| new)
        });
        (replaced, singletons)
    }
}

/// Maps the parts of union `t` by `f`, a part that is a union in the same way, keeping a union of
/// equal parts.
pub fn map_union_parts(
    u: &mut Universe,
    t: TypeId,
    f: &mut dyn FnMut(&mut Universe, TypeId) -> TypeId,
) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return f(u, t) };
    let (a, b) = (map_union_parts(u, a, f), map_union_parts(u, b, f));
    u.intern_type(Type::Or(a, b, soft))
}

/// Replaces each skolem in `t` of a union with equal parts by a new one of the union without the
/// repeated parts. dotty does so where it maps a type with a parameter clause (`SubstBindingMap`
/// of `newLikeThis`) or instantiates a type variable, but not where it simplifies another type.
pub fn joined_skolems(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let Type::Skolem(_, info) = *u.ty(part) else { return None };
        let joined = without_repeated_parts(u, info);
        (joined != info).then(|| u.fresh_skolem(joined))
    })
}

/// Whether a skolem in `t` stands for a union.
pub fn has_union_skolem(u: &mut Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
        Type::Skolem(_, info) => matches!(u.ty(info), Type::Or(..)),
        _ => false,
    })
}

/// Whether a skolem in `t` stands for a union with equal parts.
pub fn has_repeated_union(u: &mut Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
        Type::Skolem(_, info) => without_repeated_parts(u, info) != info,
        _ => false,
    })
}

/// Drops the repeated parts of union `t`.
pub fn without_repeated_parts(u: &mut Universe, t: TypeId) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return t };
    match (without_repeated_parts(u, a), without_repeated_parts(u, b)) {
        (x, y) if x == y => x,
        (x, y) => u.intern_type(Type::Or(x, y, soft)),
    }
}
