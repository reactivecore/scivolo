// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Trying candidates, each as a trial that is undone, and collecting those that fit.

use super::super::{Typer, refusal::Refusal};
use super::attempts::{CANDIDATE_OUTSIDE, complete_candidate};
use super::candidates::Candidate;
use super::history::STALE;
use super::search::AMBIGUOUS;
use crate::tpd::TNodeId;
use syntax::names::FreshCounters;

/// What `attempt` on one candidate gave.
pub enum Trial {
    /// It succeeded; `linked` if it changed the dictionary.
    Fits {
        linked: bool,
    },
    Misfit,
    /// A nested search found ambiguous candidates.
    Ambiguous,
}

/// What an undone trial leaves behind: the number of diagnostics, the fresh names made, and the number
/// of candidates recorded as failing their inline expansion.
struct Traces {
    reported: usize,
    names: FreshCounters,
    rejected: usize,
}

impl Traces {
    fn of(t: &Typer<'_>) -> Self {
        let (reported, rejected) = (t.diags.items.len(), t.history.failed_inlines.rejected_len());
        Traces { reported, names: t.fresh.counters(), rejected }
    }

    fn unchanged(&self, t: &Typer<'_>) -> bool {
        let now = Traces::of(t);
        self.reported == now.reported && self.rejected == now.rejected && self.names.is_copy_of(&now.names)
    }

    fn restore(self, t: &mut Typer<'_>) {
        t.retract_diags(self.reported);
        t.fresh.reset_counters(self.names);
        t.history.failed_inlines.truncate_rejected(self.rejected);
    }
}

/// The candidates of `group` that `attempt` accepts, each tried with the constraint, the
/// recorded fallback and the dictionary restored afterwards; `Err` if one fails other than by
/// not fitting, or if the dictionary depends on which of several candidates dotty tries.
pub fn fitting<'a>(
    t: &mut Typer<'a>,
    group: &[Candidate],
    mut attempt: impl FnMut(&mut Typer<'a>, Candidate) -> Result<TNodeId, Refusal>,
) -> Result<Vec<Candidate>, Refusal> {
    collected(t, group, |t, c| trial(t, c, &mut attempt))
}

/// Finds the candidates of `group` that are `eligible` and that `attempt` accepts, as `fitting`. Asks
/// for `eligible`, the more expensive test, after the attempt and only where that did not just fail to
/// fit; what the attempt on a candidate that is not eligible reported or refused is dropped.
pub fn fitting_eligible<'a>(
    t: &mut Typer<'a>,
    group: &[Candidate],
    mut attempt: impl FnMut(&mut Typer<'a>, Candidate) -> Result<TNodeId, Refusal>,
    eligible: impl Fn(&mut Typer<'a>, Candidate) -> bool,
) -> Result<Vec<Candidate>, Refusal> {
    collected(t, group, |t, c| {
        complete_candidate(t, c)?;
        let before = Traces::of(t);
        let tried = trial(t, c, &mut attempt);
        if matches!(tried, Ok(Trial::Misfit)) && before.unchanged(t) {
            return tried;
        }

        let (eligible, clean, _) = t.speculatively(|t| eligible(t, c));
        match eligible {
            _ if !clean => Err(CANDIDATE_OUTSIDE),
            true => tried,
            false => {
                before.restore(t);
                Ok(Trial::Misfit)
            }
        }
    })
}

/// Collects the candidates of `group` that fit by `tried`.
fn collected<'a>(
    t: &mut Typer<'a>,
    group: &[Candidate],
    mut tried: impl FnMut(&mut Typer<'a>, Candidate) -> Result<Trial, Refusal>,
) -> Result<Vec<Candidate>, Refusal> {
    let mut found = Vec::new();
    let mut linked_any = false;
    for &c in group {
        match tried(t, c)? {
            Trial::Fits { linked } => {
                found.push(c);
                linked_any |= linked;
            }
            Trial::Misfit => {}
            Trial::Ambiguous => return Err(AMBIGUOUS),
        }
    }
    if linked_any && found.len() > 1 {
        return Err(STALE);
    }
    Ok(found)
}

/// Runs `attempt` on candidate `c` with the constraint, the recorded fallback and the dictionary
/// restored afterwards; `Err` if it fails other than by not fitting or by a nested ambiguity, or
/// fails having changed the dictionary.
pub fn trial<'a>(
    t: &mut Typer<'a>,
    c: Candidate,
    attempt: &mut impl FnMut(&mut Typer<'a>, Candidate) -> Result<TNodeId, Refusal>,
) -> Result<Trial, Refusal> {
    complete_candidate(t, c)?;
    let (result, clean, linked) = t.speculatively(|t| attempt(t, c));
    match result {
        _ if !clean => Err(CANDIDATE_OUTSIDE),
        Ok(_) => Ok(Trial::Fits { linked }),
        Err(r) if (r.is_misfit() || r == AMBIGUOUS) && linked => Err(STALE),
        Err(r) if r.is_misfit() => Ok(Trial::Misfit),
        Err(AMBIGUOUS) => Ok(Trial::Ambiguous),
        Err(r) => Err(r),
    }
}
