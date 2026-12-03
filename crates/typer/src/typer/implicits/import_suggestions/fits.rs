// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala

use super::super::super::Typer;
use super::super::candidates::Candidate;
use super::super::search::{ImplicitSearch, is_misfit};
use super::ImportSuggestions;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::TypeId;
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

impl Typer<'_> {
    /// Tells whether candidate `c` gives an argument of type `pt` at `at` in `ctx`, only its
    /// type compared if `shallow`, the constraint and the dictionary restored afterwards; `None`
    /// where the attempt is refused or fails otherwise than by not fitting.
    pub fn candidate_passes(
        &mut self,
        (pt, c): (TypeId, Candidate),
        (at, ctx): (Span, Ctx),
        shallow: bool,
    ) -> Option<bool> {
        let search = ImplicitSearch::new(pt, at, ctx, 0, Vec::new());
        let (result, clean, linked) = self.speculatively(|t| search.tried(t, c, shallow));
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
