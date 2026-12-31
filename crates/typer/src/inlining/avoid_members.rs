// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Type members without alias selected on a local value going out of scope (dotty's `tryWiden`
//! in `AvoidMap`).

use super::avoid::{mentions_any, widened_value};
use super::opaque_paths::is_opaque_path;
use tasty::approx::{self, Approx, derived_select};
use tasty::{Kind, NOTHING, SymbolId, TypeId, Universe};

/// Approximates each abstract type member that `t` selects on a value of `locals`, or on a path
/// through one, by its bounds: for `type St <: Int` of an inline proxy `s`, `s.St` becomes `Int`,
/// `s.St => A` becomes `Nothing => A` and `Array[s.St]` becomes `Array[? <: Int]`. A member in
/// its own bounds, as `T <: Ordered[T]`, becomes any type there. Leaves a member with an alias,
/// one of a value whose type is a singleton, and an opaque type.
pub fn members_by_bounds(u: &mut Universe, t: TypeId, locals: &[SymbolId]) -> TypeId {
    Members { locals, expanding: &[] }.approximated(u, t, 1).hi()
}

/// The most members expanded in each other's bounds.
const MAX_EXPANDING: usize = 16;

/// The local values going out of scope and the members, each with its prefix's type, whose bounds are being approximated.
#[derive(Clone, Copy)]
struct Members<'a> {
    locals: &'a [SymbolId],
    expanding: &'a [(TypeId, SymbolId)],
}

impl Members<'_> {
    fn approximated(self, u: &mut Universe, t: TypeId, v: i8) -> Approx {
        let Some((p, member)) = self.abstract_member(u, t) else {
            return approx::map_over(u, t, v, &mut |u, part, v| self.approximated(u, part, v));
        };
        if self.expanding.contains(&member) || self.expanding.len() == MAX_EXPANDING {
            return approx::empty(u, v);
        }

        let expanding = &[self.expanding, &[member]].concat();
        let inner = Members { expanding, ..self };
        derived_select(u, t, p, Approx::Range(NOTHING, member.0), v, &mut |u, part, v| {
            inner.approximated(u, part, v)
        })
    }

    /// Finds the prefix of `t`, and that prefix's type with the member, if `t` is an abstract type
    /// member of a path through a local value whose type is no singleton, or, in the bounds of
    /// one, of such a type.
    fn abstract_member(self, u: &mut Universe, t: TypeId) -> Option<(TypeId, (TypeId, SymbolId))> {
        let (Some(p), s) = u.path_ref(t)? else { return None };
        if u.symbol(s).kind != Kind::Type || u.referenced_alias(t).is_some_and(|a| a != t) {
            return None;
        }
        let in_bounds = !self.expanding.is_empty();
        if in_bounds && u.is_unstable_prefix(p) {
            return Some((p, (p, s)));
        }
        let local = mentions_any(u, p, self.locals) && !is_opaque_path(u, t, self.locals);
        if !local && !(in_bounds && starts_unstable(u, p)) {
            return None;
        }

        let (_, x) = u.path_ref(p)?;
        if u.is_type_symbol(x) {
            return Some((p, (p, s)));
        }
        let info = widened_value(u, p)?;
        let info = u.dealias(info);
        (!u.is_singleton(info)).then_some((p, (info, s)))
    }
}

/// Whether path `t` selects its first value on a type that is no path, as `P.i.type` for `val i` of a
/// value of type `P`.
fn starts_unstable(u: &mut Universe, mut t: TypeId) -> bool {
    while let Some((Some(p), _)) = u.path_ref(t) {
        if u.is_unstable_prefix(p) {
            return true;
        }
        t = p;
    }
    false
}
