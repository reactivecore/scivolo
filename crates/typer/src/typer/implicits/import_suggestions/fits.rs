// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala

use super::super::super::Typer;
use super::super::candidates::Candidate;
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
        let site = (self.at, self.ctx);
        if !t.candidate_passes((self.formal, c), site, true)? {
            return Some(Fit::No);
        }
        Some(if t.candidate_passes((self.formal, c), site, false)? { Fit::Full } else { Fit::Head })
    }
}
