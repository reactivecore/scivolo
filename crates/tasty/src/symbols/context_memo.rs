//! Results about types remembered while the universe and the context of comparisons stay the
//! same: base types (dotty's `baseTypeCache`), member types as seen from a prefix (dotty's
//! `PreDenotation.asSeenFrom` cache), what named types stand for (dotty's
//! `NamedType.lastDenotation`) and the infos refinements give members.

use super::placeholder_reads::PlaceholderReads;
use super::{Modes, SymbolId, Universe};
use crate::shared_map::SharedMap;
use crate::subtype::Meaning;
use crate::types::{NameId, TypeId};
use std::fmt::Debug;
use std::hash::Hash;

/// Every how many hits of a memo a debug build computes the result again and compares.
const CHECKED_HIT_INTERVAL: u64 = 4;

/// The results found in one context, by the modes they were computed in and their arguments.
#[derive(Clone)]
pub struct ContextMemo<K, V> {
    context: Option<MemoContext>,
    found: SharedMap<(Modes, K), Found<V>>,
    hits: u64,
}

impl<K, V> Default for ContextMemo<K, V> {
    fn default() -> Self {
        ContextMemo { context: None, found: SharedMap::default(), hits: 0 }
    }
}

/// Holds what a remembered result depends on beside its arguments and the modes.
#[derive(Default)]
pub struct Dependencies {
    /// The symbol whose definition comparisons are made in (dotty's `ctx.owner`), if known.
    pub comparison_owner: Option<SymbolId>,
    /// How often a result asked for the comparison owner (`read_comparison_owner`).
    pub owner_reads: u64,
    /// The reads of definitions not completed yet.
    pub placeholder_reads: PlaceholderReads,
    /// Whether a remembered result is being computed again to check it (debug builds).
    pub checking_memo: bool,
}

impl Dependencies {
    /// Returns a copy for a fork of the universe: the same owner, reads and check, no placeholder
    /// reads watched.
    pub fn fork(&self) -> Self {
        Dependencies { placeholder_reads: PlaceholderReads::default(), ..*self }
    }
}

/// A result and the comparison owner it holds for, `None` if it holds for every owner.
#[derive(Clone)]
struct Found<V> {
    value: V,
    owner: Option<Option<SymbolId>>,
}

/// What the results depend on beside their arguments, the modes and the comparison owner.
#[derive(Clone, Copy, PartialEq)]
struct MemoContext {
    /// The universe's generation.
    generation: u64,
    /// How many opaque types defined outside TASTy have their aliases.
    opaque_aliases: usize,
}

/// The state a remembered computation leaves as it is: its context and modes, the binders,
/// skolems and opaque lifts made and the match type reductions taken.
#[derive(PartialEq)]
struct MemoEffects {
    context: Option<MemoContext>,
    modes: Modes,
    owner: Option<SymbolId>,
    binders: u32,
    opaque_lifts: u64,
    base_type_cuts: u64,
    refinement_cuts: u64,
    resolution_cuts: u64,
    reductions: (u32, bool),
    placeholder_reads: u64,
}

/// Runs `compute` for `key`, or gets what it gave for `key` in the same context and modes, kept
/// in the memo `memo` selects. A result is kept when computing it left the context and modes as
/// they were, made no binder, skolem or opaque lift, took no match type reduction, cut no base
/// type or resolution short (`resolution_cuts`), took no type member without its refinement
/// (`refinement_cuts`) and read no definition not completed yet (`placeholder_reads`), no refused
/// reduction, alias or comparison is recorded (`reductions_exhausted`, `aliases_exhausted`,
/// `subtypes_exhausted`) and no GADT bound is narrowed (dotty's `baseTypeOf` skipping `record`
/// while `gadt.isNarrowing`); none is kept or used while a reduction or a
/// `wildcard_param_alias` is in progress. A result whose computation asked for the
/// comparison owner (`read_comparison_owner`) is used only under the same owner, the
/// others under any. A debug build computes every `CHECKED_HIT_INTERVAL`th result it gets again
/// and panics if the two differ.
pub fn remembered<K: Hash + Eq + Clone, V: Clone + PartialEq + Debug>(
    u: &mut Universe,
    memo: fn(&mut Universe) -> &mut ContextMemo<K, V>,
    key: K,
    compute: impl FnOnce(&mut Universe) -> V,
) -> V {
    let Some(context) = context(u) else { return compute(u) };
    let (owner, key) = (u.dependencies.comparison_owner, (u.modes, key));
    let m = memo(u);
    if m.context == Some(context)
        && let Some(found) = m.found.get(&key)
        && found.owner.is_none_or(|o| o == owner)
    {
        let (value, by_owner) = (found.value.clone(), found.owner.is_some());
        m.hits += 1;
        let checked = cfg!(debug_assertions) && m.hits.is_multiple_of(CHECKED_HIT_INTERVAL);
        if by_owner {
            u.dependencies.owner_reads += 1;
        }
        if checked {
            check_again(u, &value, compute);
        }
        return value;
    }

    let (before, reads) = (effects(u), u.dependencies.owner_reads);
    let value = compute(u);
    if effects(u) == before && !u.budgets.refused() && !u.gadt.is_narrowing() {
        let by_owner = (u.dependencies.owner_reads != reads).then_some(owner);
        let m = memo(u);
        if m.context != Some(context) {
            m.found.clear();
            m.context = Some(context);
        }
        m.found.insert(key, Found { value: value.clone(), owner: by_owner });
    }
    value
}

impl Universe {
    /// Runs `compute` for what type `s` stands for through `prefix`, or gets what it gave in the
    /// same context (`remembered`).
    pub fn remembered_meaning(
        &mut self,
        s: SymbolId,
        prefix: Option<TypeId>,
        compute: impl FnOnce(&mut Universe) -> Meaning,
    ) -> Meaning {
        remembered(self, |u| &mut u.meanings, (s, prefix), compute)
    }

    /// Runs `compute` for the info a refinement gives `member` of `prefix`, its name and whether it
    /// is a type, or gets what it gave in the same context (`remembered`).
    pub fn remembered_refinement(
        &mut self,
        prefix: TypeId,
        member: (NameId, bool),
        compute: impl FnOnce(&mut Universe) -> Option<TypeId>,
    ) -> Option<TypeId> {
        remembered(self, |u| &mut u.refinements, (prefix, member), compute)
    }
}

/// Computes remembered result `value` again, unless another is being computed again, and panics
/// if the result differs where it would have been kept; restores the budgets, the GADT constraint,
/// the cyclic base class, the placeholder reads and how often the comparison owner was asked for.
fn check_again<V: PartialEq + Debug>(u: &mut Universe, value: &V, compute: impl FnOnce(&mut Universe) -> V) {
    if u.dependencies.checking_memo {
        return;
    }
    let (reads, budgets) = (u.dependencies.owner_reads, u.budgets);
    let (gadt, cyclic, placeholders) =
        (u.gadt.clone(), u.cyclic_base_class, std::mem::take(&mut u.dependencies.placeholder_reads));
    let before = effects(u);
    u.dependencies.checking_memo = true;
    let again = compute(u);
    u.dependencies.checking_memo = false;

    let kept = effects(u) == before && !u.budgets.refused() && !u.gadt.is_narrowing();
    (u.dependencies.owner_reads, u.budgets, u.gadt) = (reads, budgets, gadt);
    (u.cyclic_base_class, u.dependencies.placeholder_reads) = (cyclic, placeholders);
    assert!(!kept || again == *value, "a remembered result {value:?} differs from its computation {again:?}");
}

fn context(u: &Universe) -> Option<MemoContext> {
    let free = u.reducing == 0 && u.wildcard_aliasing.is_empty();
    free.then_some(MemoContext { generation: u.generation, opaque_aliases: u.outside.opaque_aliases.len() })
}

fn effects(u: &Universe) -> MemoEffects {
    MemoEffects {
        context: context(u),
        modes: u.modes,
        owner: u.dependencies.comparison_owner,
        binders: u.binders,
        opaque_lifts: u.budgets.opaque_lifts,
        base_type_cuts: u.budgets.base_type_cuts,
        refinement_cuts: u.budgets.refinement_cuts,
        resolution_cuts: u.budgets.resolution_cuts,
        reductions: (u.budgets.reductions_left, u.budgets.reductions_exhausted),
        placeholder_reads: u.dependencies.placeholder_reads.count,
    }
}

#[cfg(test)]
mod tests {
    use super::{CHECKED_HIT_INTERVAL, remembered};
    use crate::{SymbolId, TypeId, Universe};

    #[test]
    fn computing_a_remembered_result_again_leaves_the_universe_as_a_hit_does() {
        let mut u = Universe::empty();
        let key = (TypeId(0), SymbolId(0));
        remembered(&mut u, |u| &mut u.base_types, key, |_| None);

        for _ in 0..CHECKED_HIT_INTERVAL {
            let again = |u: &mut Universe| {
                u.budgets.subtype_steps += 1;
                u.budgets.subtypes_exhausted = true;
                u.cyclic_base_class = Some(SymbolId(0));
                u.gadt.set_narrowing();
                None
            };
            assert_eq!(remembered(&mut u, |u| &mut u.base_types, key, again), None);
        }

        assert_eq!(u.budgets.subtype_steps, 0);
        assert!(!u.budgets.refused() && u.cyclic_base_class.is_none() && !u.gadt.is_narrowing());
    }
}
