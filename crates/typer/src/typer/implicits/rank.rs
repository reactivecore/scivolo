// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Trying the candidates of a group one by one, in dotty's order, keeping the best success
//! (dotty's `rank`, `disambiguate`, `healAmbiguous`).

use super::super::state::{Parked, TyperMark};
use super::super::{Typer, refusal::Refusal};
use super::attempts::{CANDIDATE_OUTSIDE, complete_candidate};
use super::candidates::Candidate;
use super::eligible_order::in_eligible_order;
use super::misfits::{DIVERGING, OTHER_TYPE, SEARCH_TOO_LARGE, TOO_UNSPECIFIC};
use super::ranking::{compare, compare_pending};
use super::scope_paths::same_static_member;
use super::search::AMBIGUOUS;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;

/// The refusal of a ranking that depends on a comparison of candidates the typer cannot decide.
const UNDECIDED: Refusal = Refusal::gap("implicit candidates whose ranking is undecided");

/// What a successful try of a candidate gave.
#[derive(Clone, Copy)]
pub struct Found {
    pub cand: Candidate,
    /// The argument, the converted tree, or the container of the extension method.
    pub tree: TNodeId,
    /// Whether `cand` serves as the container of an extension method.
    pub extension: bool,
}

/// A search whose candidates `best_of` ranks.
pub trait Ranking {
    /// The context the candidates are compared in.
    fn ctx(&self) -> Ctx;

    /// Tells whether the first success is taken (dotty's `isCoherent`).
    fn is_coherent(&self) -> bool {
        false
    }

    /// Tells whether trying candidate `c` diverges; what it instantiates stays for the later
    /// candidates (dotty's `checkDivergence`).
    fn diverging(&self, _t: &mut Typer<'_>, _c: Candidate) -> Result<bool, Refusal> {
        Ok(false)
    }

    /// Tries candidate `c`, leaving its changes; `Err` with a misfit, `AMBIGUOUS` or
    /// `TOO_UNSPECIFIC` if it does not fit.
    fn attempt(&self, t: &mut Typer<'_>, c: Candidate) -> Result<Found, Refusal>;

    /// Compares two extension containers neither of which ranks above the other, by their methods:
    /// 1 if that of `a` ranks above, -1 if below, else 0.
    fn compare_extensions(&self, _t: &mut Typer<'_>, _a: &Found, _b: &Found) -> Result<i32, Refusal> {
        Ok(0)
    }
}

/// A success undone while others are tried.
struct Success {
    found: Found,
    state: Parked,
}

/// The first failure of a ranking that no better candidate healed.
struct Sticky {
    refusal: Refusal,
    /// The two candidates found ambiguous, if not by a nested search.
    pair: Option<(Candidate, Candidate)>,
    /// All candidates found ambiguous so far.
    ambiguous: Vec<Candidate>,
}

/// The state of one ranking.
struct Rank<'s, R> {
    search: &'s R,
    pending: Vec<Candidate>,
    best: Option<Success>,
    failure: Option<Sticky>,
    /// The pending candidates whose comparison with a success or an ambiguity is undecided.
    doubtful: Vec<Candidate>,
}

/// Tries the candidates of `group`, all of one nesting level, in dotty's order
/// (`compareEligibles`) and keeps the changes of the best success alone:
///
/// - after a success, only those not ranking below it are tried;
/// - after an ambiguity, of two successes or in a nested search of one candidate, only those
///   ranking above the ambiguous ones, one of which heals it;
/// - an extension method is taken over a conversion found before it that ranks the same.
///
/// `None` if no candidate fits, or once the search tried too many, a success dropped;
/// `Err(AMBIGUOUS)` or `Err(TOO_UNSPECIFIC)` if an ambiguity remains, also once the search tried too
/// many, its two successes recorded if the search is outermost; another `Err` if a candidate is
/// refused or a comparison the outcome depends on cannot be decided (dotty's `rank`).
pub fn best_of(
    t: &mut Typer<'_>,
    search: &impl Ranking,
    group: &[Candidate],
) -> Result<Option<Found>, Refusal> {
    let pending = in_eligible_order(t, group);
    Rank { search, pending, best: None, failure: None, doubtful: Vec::new() }.run(t)
}

impl<R: Ranking> Rank<'_, R> {
    fn run(mut self, t: &mut Typer<'_>) -> Result<Option<Found>, Refusal> {
        while !self.pending.is_empty() {
            let c = self.pending.remove(0);
            let (tried, before) = self.tried(t, c)?;
            if !matches!(tried, Err(r) if r != AMBIGUOUS && r != TOO_UNSPECIFIC) && self.doubtful.contains(&c)
            {
                before.abandon(t);
                return Err(UNDECIDED);
            }
            let last = self.pending.is_empty() && self.best.is_none() && self.failure.is_none();
            match tried {
                Ok(found) if self.search.is_coherent() || last => {
                    before.commit();
                    return Ok(Some(found));
                }
                Ok(found) => {
                    let state = before.park(t);
                    self.succeeded(t, Success { found, state })?;
                }
                Err(SEARCH_TOO_LARGE) => {
                    before.abandon(t);
                    self.best = None;
                    break;
                }
                Err(r) => {
                    before.abandon(t);
                    if r == AMBIGUOUS || r == TOO_UNSPECIFIC {
                        self.heal(t, (r, None), &[c]);
                    }
                }
            }
        }

        match (self.best.take(), self.failure.take()) {
            (Some(best), Some(failure)) if !self.heals(t, &best.found, &failure)? => Err(failure.refusal),
            (Some(best), _) => {
                best.state.resume(t);
                Ok(Some(best.found))
            }
            (None, Some(failure)) => {
                if t.history.is_outermost() {
                    t.history.ambiguity = failure.pair;
                }
                Err(failure.refusal)
            }
            (None, None) => Ok(None),
        }
    }

    /// Tries candidate `c`, giving what was before too; a misfit if it reported an
    /// error; `Err` if it met a construct outside the subset.
    fn tried(&self, t: &mut Typer<'_>, c: Candidate) -> Result<(Result<Found, Refusal>, TyperMark), Refusal> {
        complete_candidate(t, c)?;
        let diverging = self.search.diverging(t, c);
        let before = TyperMark::trial(t);
        let tried = match diverging {
            Ok(false) => self.search.attempt(t, c),
            Ok(true) => Err(DIVERGING),
            Err(r) => Err(r),
        };
        let refusal = match tried {
            _ if before.reports.refused(t) => CANDIDATE_OUTSIDE,
            Ok(_) if before.reports.failed(t) => return Ok((Err(OTHER_TYPE), before)),
            Err(r) if !r.is_misfit() && r != AMBIGUOUS => r,
            _ => return Ok((tried, before)),
        };
        before.abandon(t);
        Err(refusal)
    }

    /// Takes success `new` or keeps the best so far (dotty's `disambiguate`), or records their
    /// ambiguity.
    fn succeeded(&mut self, t: &mut Typer<'_>, new: Success) -> Result<(), Refusal> {
        let preferred = match &self.best {
            Some(best) => self.preferred(t, &best.found, &new.found)?,
            None => -1,
        };
        let c = new.found.cand;
        match (preferred, self.best.take()) {
            (1.., best) => self.best = best,
            (0, Some(best)) => {
                let b = best.found.cand;
                self.heal(t, (AMBIGUOUS, Some((b, c))), &[b, c]);
            }
            _ => {
                self.best = Some(new);
                self.retain(t, &[c], 0);
            }
        }
        Ok(())
    }

    /// 1 if success `best` is preferred over the later `new`, -1 if `new` is, 0 if neither.
    fn preferred(&self, t: &mut Typer<'_>, best: &Found, new: &Found) -> Result<i32, Refusal> {
        let (b, n) = (best.cand, new.cand);
        if b == n || same_static_member(t.u, b, n) {
            return Ok(1);
        }
        Ok(match compare(t, b, n, self.search.ctx()).ok_or(UNDECIDED)? {
            0 if new.extension && best.extension => self.search.compare_extensions(t, best, new)?,
            0 if new.extension => -1,
            rank => rank,
        })
    }

    /// Records the failure by `refusal` of the `pair`, if of one, unless there is one, and goes on
    /// with the candidates that rank above the `ambiguous` ones (dotty's `healAmbiguous`).
    fn heal(
        &mut self,
        t: &mut Typer<'_>,
        (refusal, pair): (Refusal, Option<(Candidate, Candidate)>),
        ambiguous: &[Candidate],
    ) {
        let failure = self.failure.get_or_insert(Sticky { refusal, pair, ambiguous: Vec::new() });
        failure.ambiguous.extend_from_slice(ambiguous);
        self.best = None;
        self.retain(t, ambiguous, 1);
    }

    /// Tells whether `found` ranks above the ambiguous candidates of `failure` in the scheme of
    /// the source version, not only in the other one (dotty's `betterByCurrentScheme`).
    fn heals(&self, t: &mut Typer<'_>, found: &Found, failure: &Sticky) -> Result<bool, Refusal> {
        for &a in &failure.ambiguous {
            if compare(t, found.cand, a, self.search.ctx()).ok_or(UNDECIDED)? <= 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Keeps the pending candidates that rank at least `least` against each of `others`; one whose
    /// comparison is undecided but not decided below stays and is `doubtful`.
    fn retain(&mut self, t: &mut Typer<'_>, others: &[Candidate], least: i32) {
        for d in std::mem::take(&mut self.pending) {
            let ranks: Vec<Option<i32>> = others.iter().map(|&o| self.ranks(t, d, o)).collect();
            if ranks.iter().flatten().all(|&r| r >= least) {
                self.pending.push(d);
                if ranks.contains(&None) {
                    self.doubtful.push(d);
                }
            }
        }
    }

    /// 1 if `a` ranks above `b`, -1 if below, 0 if neither; `None` if undecided.
    fn ranks(&self, t: &mut Typer<'_>, a: Candidate, b: Candidate) -> Option<i32> {
        if a == b || same_static_member(t.u, a, b) {
            Some(0)
        } else {
            compare_pending(t, a, b, self.search.ctx())
        }
    }
}
