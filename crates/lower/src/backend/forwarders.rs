// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The members of an object its static forwarders call, one per target name and erased
//! signature, as dotty's `membersBasedOnFlags` finds them after erasure.

use crate::Lower;
use crate::symbols::has;
use rustc_hash::FxHashSet;
use tasty::tags::PRIVATE;
use tasty::{Erased, Kind, SymbolId};

/// A member's target name and erased signature.
type Signature = (String, (Vec<Erased>, Erased));

/// Collects the members of `module` among those `keep` admits, one per target name and erased
/// signature, in the order of the linearization of `module` (dotty's `membersBasedOnFlags`
/// after erasure).
///
/// - Candidates: the members the bases of `module` declare, but those private ones a base
///   other than `module` declares.
/// - Of the candidates of one signature, the one `selected` gives: a class's own member hides
///   the inherited ones of its signature (`computeMembersNamed`); of those inherited from
///   different parents, a non-bridge, then a concrete one, then the one of the first base
///   (`mergeSingleDenot`).
pub fn members(
    l: &mut Lower,
    module: SymbolId,
    keep: &mut dyn FnMut(&mut Lower, SymbolId) -> bool,
) -> Vec<SymbolId> {
    let mut groups: Vec<(Signature, Vec<SymbolId>)> = Vec::new();
    for b in l.u.linearization(module) {
        for m in l.u.decls(b).unwrap_or_default() {
            if b != module && has(l.u, m, PRIVATE) || !keep(l, m) {
                continue;
            }
            let sig = signature(l, m);
            match groups.iter_mut().find(|(s, _)| *s == sig) {
                Some((_, group)) => group.push(m),
                None => groups.push((sig, vec![m])),
            }
        }
    }
    groups.iter().map(|(_, g)| selected(l, module, g)).collect()
}

fn signature(l: &mut Lower, m: SymbolId) -> Signature {
    let s = l.u.symbol(m);
    let name = s.target.clone().unwrap_or_else(|| s.name.clone());
    (name, l.u.erased_method(m))
}

/// Selects the member of `module` that dotty's member lookup gives among `members`, of one name
/// and erased signature, in linearization order: of the members whose classes a path of parents
/// from `module` reaches without passing a class declaring another of them, a non-bridge before
/// a bridge, then a concrete one before a deferred one, then the first (dotty's
/// `computeMembersNamed` and the `symScore` of `Denotation.meet`).
fn selected(l: &mut Lower, module: SymbolId, members: &[SymbolId]) -> SymbolId {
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
