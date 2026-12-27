// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The errors of an expansion, after which dotty's `InlineTyper` leaves its inline calls and
//! splices as they are.

use super::{Inlining, Unsupported};
use syntax::ast::Span;

/// The refusal of a unit with a failed expansion and no error.
const UNREPORTED: &str = "a failed inline expansion whose error is not reported";

/// Where an expansion counts its errors.
#[derive(Clone, Copy)]
pub struct ErrorScope {
    /// How many diagnostics had been reported when the innermost attempt started, the arguments
    /// of an application (dotty's reporter of a new `TyperState`, which counts from zero).
    from: usize,
    /// How many errors the attempt around the innermost expansion had reported when it started
    /// (dotty's `initialErrorCount`), `None` outside an expansion.
    initial: Option<usize>,
}

impl ErrorScope {
    /// The scope outside an expansion, after `from` diagnostics.
    pub fn outside(from: usize) -> ErrorScope {
        ErrorScope { from, initial: None }
    }
}

impl Inlining<'_> {
    /// Whether the innermost expansion has reported an error, so that no inline call and no
    /// splice in it expands any more: `{ error("a"); error("b") }` reports `a` only (dotty's
    /// `hasInliningErrors`). The arguments of an application count anew, so that those of
    /// `{ error("a"); f(error("b")) }` still expand.
    pub fn has_inlining_errors(&self) -> bool {
        let ErrorScope { from, initial } = self.errors;
        initial.is_some_and(|n| self.host.errors_reported(from) > n)
    }

    /// Starts to count the errors of an expansion; returns the scope to restore after it.
    pub fn enter_expansion_errors(&mut self) -> ErrorScope {
        let from = self.errors.from;
        let initial = Some(self.host.errors_reported(from));
        std::mem::replace(&mut self.errors, ErrorScope { from, initial })
    }

    /// Ends the count of the errors of the expansion of the call at `span`, going on with `outer`;
    /// returns whether it reported one, noted for `unreported_failure`.
    pub fn leave_expansion_errors(&mut self, outer: ErrorScope, span: Span) -> bool {
        let failed = self.has_inlining_errors();
        if failed && !self.speculating() {
            self.failed_at.get_or_insert(span);
        }
        self.errors = outer;
        failed
    }

    /// The refusal of a unit with an expansion that failed, whose inline calls stay in the tree,
    /// but without an error.
    pub fn unreported_failure(&self) -> Option<Unsupported> {
        self.failed_at.filter(|_| !self.host.has_errors()).map(|at| (at, UNREPORTED).into())
    }

    /// Starts to count the errors of the arguments of an application, typed in a `TyperState` of
    /// their own (dotty's `tryEither` in `typedApply`).
    pub fn enter_argument_errors(&mut self) {
        self.errors.from = self.host.error_count().0;
    }

    /// Runs `f` on a tree no expansion holds, an implicit argument found, whose inline calls all
    /// expand (dotty's plain `Typer` of `searchImplicitOrError`).
    pub fn outside_expansion<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let scope = ErrorScope::outside(self.host.error_count().0);
        let outer = std::mem::replace(&mut self.errors, scope);
        let result = f(self);
        self.errors = outer;
        result
    }
}
