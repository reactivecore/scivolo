// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The order in which the candidates of a group are tried (dotty's `compareEligibles`).

use super::super::Typer;
use super::candidates::Candidate;
use std::cmp::Reverse;
use tasty::SymbolId;

/// Sorts `group`, each candidate once, as dotty tries its eligible candidates
/// (`compareEligibles`): those with fewer parameters in their first clause first, then those whose
/// owner has more base classes.
pub fn in_eligible_order(t: &mut Typer<'_>, group: &[Candidate]) -> Vec<Candidate> {
    let mut keyed: Vec<(usize, Reverse<usize>, Candidate)> = Vec::new();
    for &c in group {
        if !keyed.iter().any(|&(_, _, k)| k == c) {
            let owner = t.u.symbol(c.sym).owner;
            keyed.push((first_arity(t, c), Reverse(owner.map_or(0, |o| base_classes(t, o))), c));
        }
    }
    keyed.sort_by_key(|&(arity, bases, _)| (arity, bases));
    keyed.into_iter().map(|(_, _, c)| c).collect()
}

/// How many parameters the first clause of `c`'s type has (dotty's `firstParamTypes`).
fn first_arity(t: &mut Typer<'_>, c: Candidate) -> usize {
    let info = t.u.info(c.sym);
    let info = t.u.poly(info).map_or(info, |p| p.result);
    t.u.method(info).map_or(0, |m| m.params.len())
}

/// How many base classes class `c` has, an object counting its companion class's if more
/// (dotty's `compareBaseClassesLength`).
fn base_classes(t: &mut Typer<'_>, c: SymbolId) -> usize {
    if !t.u.is_class(c) {
        return 0;
    }
    let own = t.u.linearization(c).len();
    match t.u.is_module_class(c).then(|| t.u.companion_class(c)).flatten() {
        Some(k) => own.max(t.u.linearization(k).len()),
        None => own,
    }
}
