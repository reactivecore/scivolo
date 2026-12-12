//! The pass over a unit's files in which a diagnostic was reported.

use super::Diagnostics;

/// The passes of the frontend over all files of a unit, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pass {
    Parser,
    Namer,
    Typer,
    /// The expansion of inline calls; the file is the outermost call's.
    Inlining,
}

/// The pass that reported a diagnostic, and the file of the unit, by index, it was at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportedAt {
    pub pass: Pass,
    pub file: usize,
}

impl Diagnostics {
    /// Marks the diagnostics from the `from`-th on, those not marked yet, as reported at `at`.
    pub fn mark_reported(&mut self, from: usize, at: ReportedAt) {
        let unmarked = self.items.iter_mut().skip(from).filter(|d| d.reported.is_none());
        unmarked.for_each(|d| d.reported = Some(at));
    }
}
