//! Mismatches the typer decides with less than dotty, refused rather than reported as errors.

use super::Typer;
use tasty::tags::SEALED;
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Checks whether `found` or `pt` holds a type whose conformance the typer decides with less
    /// than dotty:
    /// - `pt` a match type stuck at a case where the scrutinee's or the pattern's class is sealed
    ///   and its children are not recorded yet, as `M[S[N]]` at `case Z => …` with
    ///   `sealed trait Z` typed later in another scope: dotty decides the disjointness by them;
    /// - a type member selected on a path of an intersection type, as `vi.A` of
    ///   `vi: IntV & c.type`, whose infos dotty intersects.
    pub fn mismatch_beyond_typer(&mut self, found: TypeId, pt: TypeId) -> bool {
        self.stuck_at_sealed(pt) || [found, pt].into_iter().any(|t| self.member_of_intersection_path(t))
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

    fn member_of_intersection_path(&mut self, t: TypeId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            let prefix = match *u.ty(part) {
                Type::TypeRef(prefix, _) => prefix,
                Type::Sym(Some(prefix), s) if u.is_type_symbol(s) => prefix,
                _ => return false,
            };
            let widened = u.widen(prefix);
            matches!(u.ty(widened), Type::And(..))
        })
    }
}
