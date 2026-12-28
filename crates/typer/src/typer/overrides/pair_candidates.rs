// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//! The members that may form overriding pairs (the scope of dotty's `OverridingPairs.Cursor`).

use super::super::Typer;
use rustc_hash::FxHashMap;
use tasty::{Symbol, SymbolId};

/// The members of a class's base classes whose names two of the classes declare, in the order in
/// which dotty tries them as the overriding member: the concrete ones, then the abstract ones, each
/// from the nearest base class on, as declared there.
pub struct PairCandidates(Vec<Candidate>);

pub struct Candidate {
    pub member: SymbolId,
    /// Whether no candidate before it has its name.
    pub first: bool,
    /// The index of the next candidate of its name.
    next: Option<usize>,
}

impl PairCandidates {
    /// Collects and completes the members of `bases`, base classes in linearization order, that
    /// `keep` accepts, compared by the name `name_of` gives them.
    pub fn collect(
        t: &mut Typer<'_>,
        bases: &[SymbolId],
        name_of: impl Fn(&Symbol) -> &str,
        keep: impl Fn(&Typer<'_>, SymbolId) -> bool,
    ) -> PairCandidates {
        let mut names: FxHashMap<&str, usize> = FxHashMap::default();
        let mut first_bases: Vec<SymbolId> = Vec::new();
        let mut shared: Vec<bool> = Vec::new();
        let mut named: Vec<(SymbolId, usize)> = Vec::new();
        for &base in bases {
            for &member in t.u.symbol(base).decls.iter().filter(|&&d| keep(t, d)) {
                let name = *names.entry(name_of(t.u.symbol(member))).or_insert(shared.len());
                if name == shared.len() {
                    first_bases.push(base);
                    shared.push(false);
                }
                shared[name] |= first_bases[name] != base;
                named.push((member, name));
            }
        }
        named.retain(|&(_, name)| shared[name]);

        named.iter().for_each(|&(member, _)| t.complete(member));
        named.sort_by_cached_key(|&(member, _)| !t.is_concrete(member));

        let mut last: Vec<Option<usize>> = vec![None; shared.len()];
        let mut candidates: Vec<Candidate> = Vec::with_capacity(named.len());
        for (i, (member, name)) in named.into_iter().enumerate() {
            let previous = last[name].replace(i);
            if let Some(p) = previous {
                candidates[p].next = Some(i);
            }
            candidates.push(Candidate { member, first: previous.is_none(), next: None });
        }
        PairCandidates(candidates)
    }

    /// Lists the candidates in order.
    pub fn iter(&self) -> impl Iterator<Item = &Candidate> {
        self.0.iter()
    }

    /// Lists the members after `candidate` that have its name.
    pub fn later(&self, candidate: &Candidate) -> impl Iterator<Item = SymbolId> {
        let after = |c: &Candidate| c.next.map(|i| &self.0[i]);
        std::iter::successors(after(candidate), move |c| after(c)).map(|c| c.member)
    }
}
