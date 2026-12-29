// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//! Inherited methods with the same erased signature that do not match (dotty's
//! `ElimErasedValueType.checkNoClashes` for two inherited members).

use super::super::Typer;
use super::OverrideChecks;
use super::context_result_clashes::ComparedPairs;
use super::inherited_pairs::Parents;
use super::name_clashes::at_run_time;
use super::pair_candidates::PairCandidates;
use rustc_hash::FxHashSet;
use tasty::{Kind, Symbol, SymbolId};

impl OverrideChecks {
    /// Determines the first two methods among `pairs` of the same name and erased signature that the class
    /// inherits from base classes no parent derives from both as the class does, and that do not
    /// match, as `get` of `trait B extends A[Base]` and of `A[Sub]` in
    /// `class C extends B with A[Sub]`.
    pub fn inherited_clash(
        &self,
        t: &mut Typer<'_>,
        pairs: &mut ComparedPairs,
    ) -> Option<(SymbolId, SymbolId)> {
        let mut parents = Parents::of(t, self.cls);
        let method = |t: &Typer<'_>, d| t.u.symbol(d).kind == Kind::Def && at_run_time(t.u, d);
        let candidates = PairCandidates::collect(t, &self.bases, Symbol::run_name, method);
        candidates.iter().for_each(|c| t.complete_erased_classes(c.member));

        let mut visited = FxHashSet::default();
        for candidate in candidates.iter() {
            let d = candidate.member;
            if visited.contains(&d) {
                continue;
            }
            for m in candidates.later(candidate) {
                let (Some(od), Some(om)) = (t.u.symbol(d).owner, t.u.symbol(m).owner) else { continue };
                if od == om
                    || !pairs.contain(t, d, m)
                    || !pairs.same_name(t, d, m)
                    || pairs.erasure(t, d) != pairs.erasure(t, m)
                {
                    continue;
                }
                visited.insert(m);
                if self.common_sub_parents(t, &mut parents, (od, om)).is_empty()
                    && !self.matches_after_elim_repeated(t, d, m)
                {
                    return Some((d, m));
                }
            }
        }
        None
    }
}
