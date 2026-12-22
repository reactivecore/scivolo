// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The types of members as seen from a prefix.

use super::{Kind, SymbolId, Universe};
use crate::erasure::Erased;
use crate::types::TypeId;

/// How many meets of type bounds as member lookups do may nest before a meet intersects them
/// without comparing (dotty's `Config.LogPendingFindMemberThreshold`).
const PENDING_MEET_THRESHOLD: usize = 9;

/// How many meets one outermost meet may start inside it, as the lookups of `s.self.self.self`
/// with `type Self <: C { type Self <: outer.Self }` start without end.
const MAX_NESTED_MEETS: u32 = 10_000;

impl Universe {
    /// The type of member `m` of `prefix`; a joint member of an intersection, its joint type.
    pub fn member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        self.joint_info(prefix, m).unwrap_or_else(|| self.own_member_info(prefix, m))
    }

    /// Finds the type of `m` referred to with `prefix`: `member_info` with a prefix, else its
    /// declared type (dotty's `NamedType.info`).
    pub fn named_info(&mut self, prefix: Option<TypeId>, m: SymbolId) -> TypeId {
        match prefix {
            Some(p) => self.member_info(p, m),
            None => self.info(m),
        }
    }

    /// Erases the parameter types of method `m` as a member of `prefix`, as `erased_method` does
    /// for its declared type, as dotty's signature of a member seen from a prefix: `x: T` of a
    /// `Base[T]` member erases to `K` in a subclass of `Base[K]`.
    pub fn erased_member_params(&mut self, prefix: TypeId, m: SymbolId) -> Vec<Erased> {
        let seen = self.member_info(prefix, m);
        match seen == self.info(m) {
            true => self.erased_method(m).0,
            false => self.erased_method_type(seen).0,
        }
    }

    /// The type of member `m` of `prefix` that `m` declares; the `apply` of a dependent function
    /// type, or a term member a refinement narrows, the one its refinement gives; a type member,
    /// its info met with a refinement's.
    pub fn own_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let compute = |u: &mut Self| u.seen_member_info(prefix, m);
        super::context_memo::remembered(self, |u| &mut u.member_infos, (prefix, m), compute)
    }

    /// Whether type members `a` of `l` and `b` of `r`, seen from their prefixes, are aliases of
    /// types that differ, as `type T = Int` and `type T = String` of `B & C`, or one is an alias
    /// outside the other's bounds, as `type T = String` and `type T <: Int`.
    pub fn conflicting_aliases(&mut self, (l, a): (TypeId, SymbolId), (r, b): (TypeId, SymbolId)) -> bool {
        let (alias_a, alias_b) = (self.alias_of(a).is_some(), self.alias_of(b).is_some());
        if a == b || !alias_a && !alias_b {
            return false;
        }
        let (ia, ib) = (self.own_member_info(l, a), self.own_member_info(r, b));
        match (alias_a, alias_b) {
            (true, true) => self.dealias(ia) != self.dealias(ib),
            (true, false) => self.alias_outside(ia, ib),
            _ => self.alias_outside(ib, ia),
        }
    }

    /// Whether alias info `alias` gives a type outside the bounds of type member info `bounds`.
    fn alias_outside(&mut self, alias: TypeId, bounds: TypeId) -> bool {
        let (Some(t), Some((lo, hi))) = (self.type_alias(alias), self.bounds(bounds)) else {
            return false;
        };
        !(self.is_subtype(lo, t) && self.is_subtype(t, hi))
    }

    fn seen_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let info = self.info(m);
        match self.symbol(m).owner {
            Some(owner) if self.symbol(owner).kind == Kind::Class => {
                if let Some(refined) = self.dependent_refinement(prefix, m) {
                    return refined;
                }
                let seen = self.as_seen_from(info, prefix, owner);
                if self.symbol(m).kind.is_term()
                    && let Some(refined) = self.narrowing_refinement(prefix, m, seen)
                {
                    return refined;
                }
                match self.symbol(m).kind {
                    Kind::Type => {
                        let ranged =
                            self.alias_of(m).and_then(|a| self.alias_ranged_on_this(a, prefix, owner));
                        let own = ranged.unwrap_or_else(|| self.alias_info_seen_from_unstable(seen, prefix));
                        self.refined_unless_cyclic(prefix, m, own)
                    }
                    _ => seen,
                }
            }
            _ => info,
        }
    }

    /// Runs `meet`, which meets the bounds a refinement gives type member `m` of `prefix` with
    /// its own; runs `safe` instead, a refinement cut counted, where `meet` needs the same member
    /// of the same prefix again, as `s.Self` of `s: Self` with
    /// `type Self <: C { type Self <: outer.Self }` (dotty's `recoverable_&`), or as
    /// `meet_unless_deep` decides.
    pub fn meet_unless_cyclic<T>(
        &mut self,
        prefix: TypeId,
        m: SymbolId,
        meet: impl FnOnce(&mut Self) -> T,
        safe: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if self.meeting.contains(&(prefix, m)) {
            self.budgets.refinement_cuts += 1;
            return safe(self);
        }
        self.meeting.push((prefix, m));
        let met = self.meet_unless_deep(meet, safe);
        self.meeting.pop();
        met
    }

    /// Runs `meet`, which meets type bounds as a member lookup does; runs `safe` instead, a
    /// refinement cut counted, inside `PENDING_MEET_THRESHOLD` such meets, as for
    /// `s.self.self.self` of `s: Self` with `type Self <: C { type Self <: outer.Self }` (dotty's
    /// `safe_&` of a pending member search in `findMember`). Past `MAX_NESTED_MEETS` meets inside
    /// one outermost meet, sets `subtypes_exhausted` and runs `safe` for every later meet.
    pub fn meet_unless_deep<T>(
        &mut self,
        meet: impl FnOnce(&mut Self) -> T,
        safe: impl FnOnce(&mut Self) -> T,
    ) -> T {
        match self.pending_meets {
            0 => self.budgets.nested_meets = 0,
            _ => self.budgets.nested_meets += 1,
        }
        self.budgets.subtypes_exhausted |= self.budgets.nested_meets > MAX_NESTED_MEETS;
        if self.budgets.subtypes_exhausted || self.pending_meets >= PENDING_MEET_THRESHOLD {
            self.budgets.refinement_cuts += 1;
            return safe(self);
        }
        self.pending_meets += 1;
        let met = meet(self);
        self.pending_meets -= 1;
        met
    }

    /// `own`, the info of type member `m` seen from `prefix`, met with a refinement's; `own`
    /// where finding the refinement needs this member of this prefix again (a cyclic reference).
    fn refined_unless_cyclic(&mut self, prefix: TypeId, m: SymbolId, own: TypeId) -> TypeId {
        if self.refining.contains(&(prefix, m)) {
            self.budgets.refinement_cuts += 1;
            return own;
        }
        self.refining.push((prefix, m));
        let met = self.refinement_met(prefix, m, own);
        self.refining.pop();
        met
    }
}
