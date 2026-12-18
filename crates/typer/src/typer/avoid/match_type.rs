// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::Avoid;
use crate::typer::Typer;
use crate::typer::approx::{self, Approx};
use tasty::{NOTHING, TypeId, TypeList};

impl Avoid<'_> {
    /// Approximates the match type of `bound` and `scrutinee` with `cases` (dotty's `mapOver` of
    /// a `MatchType` and `derivedMatchType` of an `ApproximatingTypeMap`): the range from
    /// `Nothing` to its bound where only the scrutinee is approximated, as `Tuple.Union[t.type]`
    /// of a local `t`. dotty's range there is the bound's bounds (upstream bug 90).
    pub fn match_type(
        self,
        t: &mut Typer,
        (bound, scrutinee): (TypeId, TypeId),
        cases: TypeList,
        v: i8,
    ) -> Option<Approx> {
        let bound = self.at(t, bound, v)?;
        let scrutinee = self.at(t, scrutinee, 0)?;
        if let (Approx::Exact(b), Approx::Range(..)) = (bound, scrutinee) {
            let hi = t.u.bounds(b).map_or(b, |(_, hi)| hi);
            return Some(approx::range(t.u, Approx::Exact(NOTHING), Approx::Exact(hi), v));
        }

        let cases = t.u.types_of(cases).to_vec();
        let cases: Vec<Approx> = cases.iter().map(|&c| self.at(t, c, v)).collect::<Option<_>>()?;
        Some(approx::derived_match(t.u, bound, scrutinee, &cases, v))
    }
}
