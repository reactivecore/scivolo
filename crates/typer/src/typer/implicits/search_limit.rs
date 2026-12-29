// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala

use super::super::{Recorded, Typer, errors, refusal::Refusal};
use super::explanation::located;
use super::misfits::SEARCH_TOO_LARGE;
use syntax::ast::Span;

/// The refusal of a program without errors one of whose searches tried too many candidates.
const ENDED_EARLY: Refusal = Refusal::gap("implicit search over -Ximplicit-search-limit");

impl Typer<'_> {
    /// Counts a candidate about to be tried by a search at `at`, from one again at an outermost
    /// one; fails if the searches nested in the outermost one tried as many as
    /// `-Ximplicit-search-limit` allows, and warns for the first such candidate, also if the search
    /// is a trial (dotty's `searchTooLarge`). As each nesting level tries one, it also bounds how
    /// deep they nest.
    pub fn count_try(&mut self, at: Span) -> Result<(), Refusal> {
        if self.history.open.is_empty() {
            self.history.tries = 1;
            return Ok(());
        }
        let limit = self.implicit_search_limit;
        if self.history.tries <= limit {
            self.history.tries += 1;
            return Ok(());
        }
        if self.history.tries == limit.saturating_add(1) {
            self.history.tries += 1;
            self.history.ended_early.get_or_insert(at);
            self.warn_search_too_large(at);
        }
        Err(SEARCH_TOO_LARGE)
    }

    /// Counts what dotty tries beyond our search, begun after `before` tries, for the `T` of a nested
    /// `NotGiven[T]` at `at`: `NotGiven.amb1`, `amb2` and the search again for the second.
    pub fn count_negation(&mut self, before: u32, at: Span) {
        if self.history.open.is_empty() {
            return;
        }
        let searched = self.history.tries.saturating_sub(before);
        for _ in 0..searched.saturating_add(2) {
            if self.count_try(at).is_err() {
                return;
            }
        }
    }

    /// Takes the refusal of the first search that tried too many candidates, for a program without
    /// errors, as one another given, a `NotGiven`, `summonFrom` or a default argument accepts.
    pub fn take_search_ended_early(&mut self) -> Option<Recorded> {
        self.history.ended_early.take().map(|at| ENDED_EARLY.at(at))
    }

    /// Reports the search open at `at` as too large, kept when the trials around are undone.
    fn warn_search_too_large(&mut self, at: Span) {
        let root = &self.history.open[0];
        let (sym, pt) = (root.cand.sym, root.pt);
        let candidate = located(self, sym).unwrap_or_else(|| self.u.symbol(sym).name.clone());
        let shown = self.message_text(pt).unwrap_or_else(|| self.u.show_user(pt));
        let root = format!("{candidate}  for  {shown}}}");
        let from = self.diags.items.len();
        self.warning_at(at, errors::implicit_search_too_large(self.implicit_search_limit, &root));
        self.late.completion_diags.extend_from_slice(&self.diags.items[from..]);
    }
}
