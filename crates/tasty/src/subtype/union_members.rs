// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! What a type member selected on a union of values stands for (dotty's `goOr` of `findMember`
//! and `orDominator`).

use super::meaning::{meaning, refined_meaning};
use super::refs::Meaning;
use crate::types::{NameId, Type, TypeId};
use crate::{Kind, MAX_STEPS, SymbolId, Universe};

impl Universe {
    /// Checks whether `t` refers to a member of a value that is no path, as `H().g`.
    pub fn is_unstable_member(&mut self, t: TypeId) -> bool {
        let member = self.sym_of(t).or_else(|| self.resolve_ref(t));
        member.is_some_and(|s| self.symbol(s).kind.is_term()) && !self.is_value_path(t)
    }

    /// Determines the bounds of `t`, a type member selected on a union, where it is abstract, as
    /// `A & B` and `A | B` for the `R` of a value of `G { type R = A }` or of one of
    /// `G { type R = B }` (dotty's `goOr` of `findMember`); `None` for another type.
    pub fn union_member_bounds(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        let (Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _)) = *self.ty(t) else { return None };
        if !matches!(self.ty(prefix), Type::Or(..)) {
            return None;
        }
        let selected = match *self.ty(t) {
            Type::Sym(_, s) => meaning(self, s, Some(prefix)),
            Type::TypeRef(_, name) => refined_meaning(self, prefix, name)?,
            _ => return None,
        };
        match selected {
            Meaning::Abstract(lo, hi) => Some((lo, hi)),
            _ => None,
        }
    }
}

/// Finds the alias that both `p` and `q`, the sides of a union of values, give type member `name`,
/// one of them at least by a refinement, as `Int` for the `R` of two values of `G { type R = Int }`,
/// or the class that both apply, as `Int` for the `R` of `T[A] | T[B]` with `class T[X] { type R = Int }`.
pub fn shared_alias(u: &mut Universe, (p, q): (TypeId, TypeId), name: NameId) -> Option<TypeId> {
    let of_class = applied_class(u, p).is_some_and(|c| applied_class(u, q) == Some(c));
    if !of_class && !joins_refinements(u, p, q) {
        return None;
    }
    let members = [p, q].map(|side| u.intern_type(Type::TypeRef(side, name)));
    let [on_p, on_q] = members.map(|member| u.dealias(member));
    let same = on_p == on_q || u.is_subtype(on_p, on_q) && u.is_subtype(on_q, on_p);
    if of_class {
        return (same && on_p != members[0]).then(|| u.intern_type(Type::Alias(on_p)));
    }

    let info = u.refinement_named(p, name).or_else(|| u.refinement_named(q, name));
    let info = info.filter(|&i| matches!(u.ty(i), Type::Alias(_)))?;
    let Type::Alias(alias) = *u.ty(info) else { return None };
    let alias = u.dealias(alias);
    (same && (alias == on_p || alias == on_q)).then_some(info)
}

/// Finds the class that `t` applies to arguments, as `T` for `T[Int]`.
fn applied_class(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let t = u.dealias(t);
    let (tycon, _) = u.applied(t)?;
    let class = u.sym_of(tycon).or_else(|| u.resolve_ref(tycon))?;
    (u.symbol(class).kind == Kind::Class).then_some(class)
}

/// Finds the two sides of the union that `prefix` is, or that it is a value of, as `u` of
/// `val u: g1.type | g2.type`.
pub fn union_parts(u: &mut Universe, prefix: TypeId) -> Option<(TypeId, TypeId)> {
    let mut t = prefix;
    for _ in 0..MAX_STEPS {
        if !u.is_singleton(t) {
            break;
        }
        t = u.widen_once(t)?;
        t = u.dealias(t);
    }
    match *u.ty(t) {
        Type::Or(p, q, _) => Some((p, q)),
        _ => None,
    }
}

/// Tells whether the join of `p` and `q` keeps the refinements both have: not if both are classes
/// with refinements, as `G { type R = Int } | G { type R = Int }`, which join to `G`, or both
/// members of values that are no paths, as `H().g | H().g`, but if one is a value (dotty's
/// `approximateOr`, which widens a value and drops the part below the other before it intersects
/// the base classes).
pub fn joins_refinements(u: &mut Universe, p: TypeId, q: TypeId) -> bool {
    if u.is_unstable_member(p) && u.is_unstable_member(q) {
        return false;
    }
    [p, q].into_iter().any(|t| {
        let mut t = u.dealias(t);
        while let Type::Refined(parent, ..) = *u.ty(t) {
            t = u.dealias(parent);
        }
        let class = u.applied(t).map_or(t, |(tycon, _)| tycon);
        !u.sym_of(class).or_else(|| u.resolve_ref(class)).is_some_and(|s| u.symbol(s).kind == Kind::Class)
    })
}

/// Determines what a type member of a union of values stands for that both give an alias, `on_p`
/// and `on_q`: the alias if it is the same, as `Int` for the `R` of two values of
/// `G { type R = Int }`, else a type between the intersection and the union of the two (dotty's
/// `goOr` of `findMember`, which searches the join, whose refinements `mergeRefinedOrApplied` joins).
pub fn joined(u: &mut Universe, on_p: Meaning, on_q: Meaning) -> Option<Meaning> {
    let (Meaning::Alias(on_p), Meaning::Alias(on_q)) = (on_p, on_q) else { return None };
    if u.dealias(on_p) == u.dealias(on_q) {
        return Some(Meaning::Alias(on_p));
    }
    Some(Meaning::Abstract(u.glb(on_p, on_q), u.lub(on_p, on_q)))
}
