// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala

use super::super::super::Typer;
use super::super::candidates::Candidate;
use super::super::search::{ImplicitSearch, is_misfit};
use super::ImportSuggestions;
use tasty::tags::{INLINE, MACRO};

/// How implicit `c` fits the type searched for.
#[derive(PartialEq)]
pub enum Fit {
    No,
    /// Its result type fits, not its own implicit arguments (dotty's head match).
    Head,
    Full,
}

impl ImportSuggestions {
    /// Decides how candidate `c` fits: dotty's `shallowTest`, then its `deepTest`, each tried
    /// with the constraint and the dictionary restored afterwards; `None` for an inline or macro
    /// candidate, whose test may time out in dotty, or where a test is refused.
    pub fn fit(&self, t: &mut Typer<'_>, c: Candidate) -> Option<Fit> {
        let flags = t.u.symbol(c.sym).flags;
        if flags.has(INLINE) || flags.has(MACRO) {
            return None;
        }
        if !self.passes(t, c, true)? {
            return Some(Fit::No);
        }
        Some(if self.passes(t, c, false)? { Fit::Full } else { Fit::Head })
    }

    /// Whether candidate `c` gives an argument, only its type compared if `shallow`; `None` where
    /// the attempt is refused or fails otherwise than by not fitting.
    fn passes(&self, t: &mut Typer<'_>, c: Candidate, shallow: bool) -> Option<bool> {
        let search = ImplicitSearch::new(self.formal, self.at, self.ctx, 0, Vec::new());
        let (result, clean, linked) = t.speculatively(|t| search.tried(t, c, shallow));
        match result {
            _ if !clean || linked => None,
            Ok(_) => Some(true),
            Err(what) if what == SHALLOW_MISFIT || !shallow && is_misfit(what) => Some(false),
            Err(_) => None,
        }
    }
}

/// The failure of a candidate whose type does not fit.
const SHALLOW_MISFIT: &str = "implicit of another type";
