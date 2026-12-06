// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member of an object a static forwarder calls, among the members of one name and erased
//! signature, as dotty's member lookup finds it after erasure.

use crate::Lower;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId};

/// Selects the member of `module` that dotty's member lookup gives among `members`, of one name
/// and erased signature, in linearization order: of the members whose classes a path of parents
/// from `module` reaches without passing a class declaring another of them, a non-bridge before
/// a bridge, then a concrete one before a deferred one, then the first (dotty's
/// `computeMembersNamed` and the `symScore` of `Denotation.meet`).
pub fn selected(l: &mut Lower, module: SymbolId, members: &[SymbolId]) -> SymbolId {
    let owner = |l: &Lower, m: SymbolId| l.u.symbol(m).owner;
    let owners: FxHashSet<SymbolId> = members.iter().filter_map(|&m| owner(l, m)).collect();
    let (mut reached, mut work) = (FxHashSet::default(), vec![module]);
    while let Some(c) = work.pop() {
        if !reached.insert(c) || owners.contains(&c) {
            continue;
        }
        for p in l.u.parents(c) {
            work.extend(l.u.class_symbol(p));
        }
    }
    let mut best: Option<(SymbolId, (bool, bool))> = None;
    for &m in members {
        if !owner(l, m).is_some_and(|o| reached.contains(&o)) {
            continue;
        }
        let rank = (l.is_bridge(m), is_deferred(l, m));
        if best.is_none_or(|(_, r)| rank < r) {
            best = Some((m, rank));
        }
    }
    best.map_or(members[0], |(m, _)| m)
}

/// Tells whether member `m` has no body; a parameter of a library class has one.
pub fn is_deferred(l: &mut Lower, m: SymbolId) -> bool {
    match l.u.symbol(m).tree.is_some() {
        true => l.u.symbol(m).kind != Kind::Param && l.u.body(m).is_none(),
        false => l.u.is_deferred(m),
    }
}
