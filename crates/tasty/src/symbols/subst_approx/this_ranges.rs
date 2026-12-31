// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Type aliases whose `this` a prefix that is not a path stands for, approximated by ranges
//! (dotty's `toPrefix` of `AsSeenFromMap` with an illegal prefix).

use crate::NOTHING;
use crate::approx::{self, Approx};
use crate::symbols::base_types::MAX_DEPTH;
use crate::symbols::{Kind, SymbolId, Universe};
use crate::types::{Type, TypeId};

/// The prefix the approximation sees a type from, whether it met a selection on `this` it does
/// not approximate, and how many aliases it may still follow.
struct Ranging {
    prefix: TypeId,
    unsupported: bool,
    depth: u32,
}

impl Universe {
    /// Determines the bounds of type alias `alias` of class `owner`, `= x`, seen from `prefix`, a
    /// type that is not a path, when `x` refers to the `this` of `owner`: at the invariant place
    /// of an alias that `this` is the range up to `prefix`, so a class it selects the range up to
    /// that class on `prefix`, and an alias member it selects its alias: `>: Nothing <: B#C` for
    /// `type T = C` of trait `B` seen from `B` (dotty's `toPrefix` with an illegal prefix,
    /// `derivedSelect`, `tryWiden` and `derivedAlias` of `AsSeenFromMap`). `None` where no range
    /// remains, for a type lambda, and where `x` selects on that `this` a term or an abstract
    /// type member: those are left to `as_seen_from`.
    pub fn alias_ranged_on_this(&mut self, alias: TypeId, prefix: TypeId, owner: SymbolId) -> Option<TypeId> {
        let plain = !matches!(self.ty(alias), Type::Lambda { .. } | Type::Bounds(..));
        if plain && let Some((lo, hi)) = self.alias_ranged_on_union(alias, prefix, owner) {
            return Some(self.intern_type(Type::Bounds(lo, hi)));
        }
        if !plain || !self.is_unstable_prefix(prefix) || !self.refers_to_this_of(alias, owner) {
            return None;
        }

        let mut r = Ranging { prefix, unsupported: false, depth: MAX_DEPTH };
        let ranged = self.ranged_on_this(alias, 0, owner, &mut r);
        let (Approx::Range(lo, hi), false) = (ranged, r.unsupported) else { return None };
        let (lo, hi) = (self.as_seen_from(lo, prefix, owner), self.as_seen_from(hi, prefix, owner));
        Some(self.intern_type(Type::Bounds(lo, hi)))
    }

    /// Whether `t` refers to the `this` of class `owner`.
    fn refers_to_this_of(&mut self, t: TypeId, owner: SymbolId) -> bool {
        self.any_part_mut(t, &mut |u, x| u.is_this_of(x, owner))
    }

    /// Whether `t` is the `this` of class `owner` or of a class deriving from it.
    fn is_this_of(&mut self, t: TypeId, owner: SymbolId) -> bool {
        let Type::This(c) = *self.ty(t) else { return false };
        self.class_symbol(c).is_some_and(|c| self.derives_from(c, owner))
    }

    /// `t`, in class `owner`, at variance `v` with the `this` of `owner` at a place not covariant
    /// the range up to the prefix of `r`, a class selected on it the range up to that class on
    /// the prefix, an alias member selected on it its alias; a class type parameter selected on
    /// it stays, for `as_seen_from` to replace. Marks `r` unsupported for another selection on it.
    fn ranged_on_this(&mut self, t: TypeId, v: i8, owner: SymbolId, r: &mut Ranging) -> Approx {
        if self.is_this_of(t, owner) {
            return approx::range(self, Approx::Exact(NOTHING), Approx::Exact(r.prefix), v);
        }
        if let Type::Sym(Some(p), s) = *self.ty(t)
            && self.is_this_of(p, owner)
        {
            return self.selected_on_this(t, p, s, v, owner, r);
        }
        approx::map_over(self, t, v, &mut |u, x, v| u.ranged_on_this(x, v, owner, r))
    }

    /// Reference `t` to member `s` of `this`, the `this` of class `owner` that the prefix of `r`
    /// stands for, approximated at variance `v` as `ranged_on_this` does; an alias member seen
    /// from `this` first.
    fn selected_on_this(
        &mut self,
        t: TypeId,
        this: TypeId,
        s: SymbolId,
        v: i8,
        owner: SymbolId,
        r: &mut Ranging,
    ) -> Approx {
        if self.class_param(t).is_some() {
            return Approx::Exact(t);
        }
        if self.symbol(s).kind == Kind::Class {
            let on_prefix = self.intern_type(Type::Sym(Some(r.prefix), s));
            return approx::range(self, Approx::Exact(NOTHING), Approx::Exact(on_prefix), v);
        }
        let alias = self.alias_of(s).filter(|_| self.symbol(s).kind == Kind::Type);
        match (alias, self.symbol(s).owner, r.depth.checked_sub(1)) {
            (Some(alias), Some(member_owner), Some(depth)) => {
                r.depth = depth;
                let seen = self.as_seen_from(alias, this, member_owner);
                self.ranged_on_this(seen, v, owner, r)
            }
            _ => {
                r.unsupported = true;
                Approx::Exact(t)
            }
        }
    }
}
