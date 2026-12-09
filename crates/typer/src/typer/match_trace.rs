// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/MatchTypeTrace.scala
//   compiler/src/dotty/tools/dotc/typer/ErrorReporting.scala
//! The note on a match type that does not reduce, which dotty adds to a type mismatch.

use super::Typer;
use tasty::{StuckCase, Type, TypeId};

impl Typer<'_> {
    /// Determines the note dotty's `matchReductionAddendum` adds to a type mismatch of `found`
    /// with `expected`: the trace of `M[X]` where the first of them that involves a match type is
    /// a match alias application stopped at a case without captures, else none. `None` where a type
    /// the note shows is not shown as dotty shows it.
    pub fn match_reduction_note(&mut self, found: TypeId, expected: TypeId) -> Option<String> {
        for t in [found, expected] {
            if !self.u.involves_match(t) {
                continue;
            }
            let Some(stuck) = self.u.stuck_case(t) else { return Some(String::new()) };
            return self.stuck_note(t, &stuck);
        }
        Some(String::new())
    }

    /// The note for match alias application `t` stopped at `stuck` (dotty's
    /// `MatchTypeTrace.record` with a `TryReduce` and a `Stuck` entry).
    fn stuck_note(&mut self, t: TypeId, stuck: &StuckCase) -> Option<String> {
        let alias = self.plain_text_with(t, true)?;
        let scrut = self.plain_text_with(stuck.scrutinee, true)?;
        let case = self.case_text(stuck.case)?;
        let mut note = format!(
            "\n\nNote: a match type could not be fully reduced:\n\n  trying to reduce  {alias}\n  failed since selector {scrut}\n  does not match  {case}\n  and cannot be shown to be disjoint from it either."
        );
        if !stuck.remaining.is_empty() {
            let s = if stuck.remaining.len() == 1 { "" } else { "s" };
            let cases = stuck.remaining.iter().map(|&c| self.case_text(c)).collect::<Option<Vec<_>>>()?;
            note += &format!(
                "\n  Therefore, reduction cannot advance to the remaining case{s}\n\n    {}",
                cases.join("\n    ")
            );
        }
        Some(note)
    }

    /// Match case `case` as dotty's `MatchTypeTrace.caseText` shows it, `case _ => B` for a
    /// pattern of `Any`.
    pub fn case_text(&mut self, case: TypeId) -> Option<String> {
        let Type::MatchCase(pat, body) = *self.u.ty(case) else { return None };
        let any = self.u.class_symbol(pat) == Some(self.u.defn().any) && self.u.applied(pat).is_none();
        let pat = if any { "_".to_owned() } else { self.plain_text_with(pat, true)? };
        Some(format!("case {pat} => {}", self.plain_text_with(body, true)?))
    }
}
