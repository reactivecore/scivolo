//! Mismatches the typer decides with less than dotty, refused rather than reported as errors.

use super::Typer;
use tasty::tags::SEALED;
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Checks whether `pt` is a type whose conformance the typer decides with less than dotty: a
    /// match type stuck at a case where the scrutinee's or the pattern's class is sealed and its
    /// children are not recorded yet, as `M[S[N]]` at `case Z => …` with `sealed trait Z` typed
    /// later in another scope: dotty decides the disjointness by them.
    pub fn mismatch_beyond_typer(&mut self, pt: TypeId) -> bool {
        self.stuck_at_sealed(pt)
    }

    fn stuck_at_sealed(&mut self, pt: TypeId) -> bool {
        let Some(stuck) = self.u.stuck_case(pt) else { return false };
        let case = match *self.u.ty(stuck.case) {
            Type::Lambda { result, .. } => result,
            _ => stuck.case,
        };
        let Type::MatchCase(pat, _) = *self.u.ty(case) else { return false };
        [stuck.scrutinee, pat].into_iter().any(|t| {
            let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
            self.u
                .class_symbol(tycon)
                .is_some_and(|c| self.u.symbol(c).flags.has(SEALED) && !self.u.knows_children(c))
        })
    }
}
