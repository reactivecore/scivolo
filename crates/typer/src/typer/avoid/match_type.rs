// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::Avoid;
use crate::typer::Typer;
use crate::typer::approx::{self, Approx};
use tasty::{TypeId, TypeList};

impl Avoid<'_> {
    /// Approximates the match type of `bound` and `scrutinee` with `cases`: its bound's bounds
    /// where the scrutinee is approximated, as `Tuple.Union[t.type]` of a local `t` (dotty's
    /// `mapOver` of a `MatchType` and `derivedMatchType` of an `ApproximatingTypeMap`).
    pub fn match_type(
        self,
        t: &mut Typer,
        (bound, scrutinee): (TypeId, TypeId),
        cases: TypeList,
        v: i8,
    ) -> Option<Approx> {
        let bound = self.at(t, bound, v)?;
        let scrutinee = self.at(t, scrutinee, 0)?;
        let cases = t.u.types_of(cases).to_vec();
        let cases: Vec<Approx> = cases.iter().map(|&c| self.at(t, c, v)).collect::<Option<_>>()?;
        Some(approx::derived_match(t.u, bound, scrutinee, &cases, v))
    }
}
