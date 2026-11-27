// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/MatchTypeTrace.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! The case at which a match alias stops reducing, as dotty's match type traces name it.

use super::super::{Cmp, NoVars};
use super::MAX_TOTAL_REDUCTIONS;
use super::reduce::Outcome;
use super::spec::Spec;
use crate::Universe;
use crate::types::{Type, TypeId};

/// A match alias application whose scrutinee neither matches a case nor is disjoint from it, all
/// cases before it disjoint (dotty's `TraceEntry.Stuck`).
pub struct StuckCase {
    pub scrutinee: TypeId,
    /// The case, a `MatchCase` type.
    pub case: TypeId,
    pub remaining: Vec<TypeId>,
}

impl Universe {
    /// Determines the case at which match alias application `t`, as `M[X]`, stops reducing, as
    /// dotty's `MatchTypeTrace.record(t.tryNormalize)` traces it. `None` where `t` reduces, is no
    /// application of a match alias, or stops otherwise: by a case with captures, an uninhabited
    /// scrutinee, no case matching, or a scrutinee or pattern that involves another match type,
    /// whose trace dotty may record instead.
    pub fn stuck_case(&mut self, t: TypeId) -> Option<StuckCase> {
        if self.is_match(t) || !matches!(self.ty(t), Type::Applied(..)) || self.try_normalize(t).is_some() {
            return None;
        }
        let m = self.underlying_match(t)?;
        Cmp::new(self, &mut NoVars).stuck_case(m)
    }

    /// Whether a part of `t` is a match type or an application of a match alias.
    pub fn involves_match(&mut self, t: TypeId) -> bool {
        let mut found = false;
        self.map_type(t, &mut |u, part| {
            found |= u.is_match(part)
                || matches!(u.ty(part), Type::Applied(..)) && u.underlying_match(part).is_some();
            None
        });
        found
    }
}

impl Cmp<'_> {
    fn stuck_case(&mut self, m: TypeId) -> Option<StuckCase> {
        let Type::Match { scrutinee, cases, .. } = *self.u.ty(m) else { return None };
        if self.u.reducing == 0 {
            self.u.reductions_left = MAX_TOTAL_REDUCTIONS;
        }
        let exhausted = std::mem::take(&mut self.u.reductions_exhausted);
        self.u.reducing += 1;
        let frozen = std::mem::replace(&mut self.frozen, true);

        let scrutinee = self.u.dealias(scrutinee);
        let scrutinee = self.fixed(scrutinee);
        let scrut = self.normal(scrutinee);
        let cases = self.u.types_of(cases).to_vec();
        let mut stuck = None;
        if !self.u.involves_match(scrut) {
            for (i, &case) in cases.iter().enumerate() {
                let Spec::SubTypeTest(pat, body) = self.analyze(case) else { break };
                if self.u.involves_match(pat) {
                    break;
                }
                match self.match_sub_type_test(scrut, pat, body) {
                    Outcome::Disjoint => continue,
                    Outcome::Stuck if !self.recur(scrut, pat) => {
                        let remaining = cases[i + 1..].to_vec();
                        stuck = Some(StuckCase { scrutinee: scrut, case, remaining });
                    }
                    _ => {}
                }
                break;
            }
        }

        self.frozen = frozen;
        self.u.reducing -= 1;
        let refused = std::mem::replace(&mut self.u.reductions_exhausted, exhausted);
        stuck.filter(|_| !refused)
    }
}
