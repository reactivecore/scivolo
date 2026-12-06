//! Results about types remembered while the universe and the context of comparisons stay the
//! same: base types (dotty's `baseTypeCache`), member types as seen from a prefix (dotty's
//! `PreDenotation.asSeenFrom` cache) and what named types stand for (dotty's
//! `NamedType.lastDenotation`).

use super::{SymbolId, Universe};
use crate::shared_map::SharedMap;
use crate::subtype::Meaning;
use crate::types::TypeId;
use crate::{MatchTypeRules, NullMode};
use std::hash::Hash;

/// The results found in one context, by their arguments.
#[derive(Clone)]
pub struct ContextMemo<K, V> {
    context: Option<MemoContext>,
    found: SharedMap<K, Found<V>>,
}

impl<K, V> Default for ContextMemo<K, V> {
    fn default() -> Self {
        ContextMemo { context: None, found: SharedMap::default() }
    }
}

/// A result and the comparison owner it holds for, `None` if it holds for every owner.
#[derive(Clone)]
struct Found<V> {
    value: V,
    owner: Option<Option<SymbolId>>,
}

/// What the results depend on beside their arguments and the comparison owner.
#[derive(Clone, Copy, PartialEq)]
struct MemoContext {
    /// The universe's generation.
    generation: u64,
    null_mode: NullMode,
    checks_bounds_or_self_type: bool,
    opaques_elided: bool,
    /// How many opaque types defined outside TASTy have their aliases.
    opaque_aliases: usize,
    rules: MatchTypeRules,
    distributes_and: bool,
}

/// The state a remembered computation leaves as it is: its context, the binders, skolems and
/// opaque lifts made and the match type reductions taken.
#[derive(PartialEq)]
struct MemoEffects {
    context: Option<MemoContext>,
    owner: Option<SymbolId>,
    binders: u32,
    opaque_lifts: u64,
    base_type_cuts: u64,
    refinement_cuts: u64,
    reductions: (u32, bool),
}

/// Runs `compute` for `key`, or gets what it gave for `key` in the same context, kept in the
/// memo `memo` selects. A result is kept when computing it left the context as it was, made no
/// binder, skolem or opaque lift, took no match type reduction, cut no base type short and took no type member without its
/// refinement (`refinement_cuts`), no
/// refused reduction, alias or comparison is recorded (`reductions_exhausted`, `aliases_exhausted`,
/// `subtypes_exhausted`) and no GADT bound is narrowed (dotty's
/// `baseTypeOf` skipping `record` while `gadt.isNarrowing`); none is kept or used while a
/// resolution, a reduction or a `wildcard_param_alias` is in progress. A result whose computation
/// asked for the comparison owner (`read_comparison_owner`) is used only under the same owner, the
/// others under any.
pub fn remembered<K: Hash + Eq + Clone, V: Clone>(
    u: &mut Universe,
    memo: fn(&mut Universe) -> &mut ContextMemo<K, V>,
    key: K,
    compute: impl FnOnce(&mut Universe) -> V,
) -> V {
    let Some(context) = context(u) else { return compute(u) };
    let owner = u.comparison_owner;
    let m = memo(u);
    if m.context == Some(context)
        && let Some(found) = m.found.get(&key)
        && found.owner.is_none_or(|o| o == owner)
    {
        let (value, by_owner) = (found.value.clone(), found.owner.is_some());
        if by_owner {
            u.owner_reads += 1;
        }
        return value;
    }

    let (before, reads) = (effects(u), u.owner_reads);
    let value = compute(u);
    if effects(u) == before && !u.budgets.refused() && !u.gadt.is_narrowing() {
        let by_owner = (u.owner_reads != reads).then_some(owner);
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
}

fn context(u: &Universe) -> Option<MemoContext> {
    let free = u.resolving == 0 && u.reducing == 0 && u.wildcard_aliasing.is_empty();
    free.then_some(MemoContext {
        generation: u.generation,
        null_mode: u.null_mode,
        checks_bounds_or_self_type: u.checks_bounds_or_self_type,
        opaques_elided: u.opaques_elided,
        opaque_aliases: u.opaque_aliases.len(),
        rules: u.match_type_rules,
        distributes_and: u.distributes_and,
    })
}

fn effects(u: &Universe) -> MemoEffects {
    MemoEffects {
        context: context(u),
        owner: u.comparison_owner,
        binders: u.binders,
        opaque_lifts: u.budgets.opaque_lifts,
        base_type_cuts: u.budgets.base_type_cuts,
        refinement_cuts: u.budgets.refinement_cuts,
        reductions: (u.budgets.reductions_left, u.budgets.reductions_exhausted),
    }
}
