//! Whether `typeCheckErrors` lists dotty's message of an implicit argument no implicit supplies in
//! the code of `typeChecks`.

use super::Typer;
use super::implicit_suppliers::Suppliers;
use super::implicits::candidates::Candidate;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::tags::{EXTENSION, GIVEN, IMPLICIT};
use tasty::{SymbolId, TypeId};

/// Whether `typeCheckErrors` lists dotty's message of a missing implicit argument.
pub enum Listing {
    /// Listed, with the addendum of dotty's import suggestions after it, `""` for none.
    Listed(String),
    Unlisted,
}

impl Typer<'_> {
    /// Whether dotty's message of a missing argument of type `formal` for method `meth` is the one
    /// the typer knows: not of an implicit or extension method, not by name, of no object's class,
    /// in a unit and `typeChecks` code that derive no instance.
    pub fn unsupplied_is_certain(&mut self, formal: TypeId, meth: Option<SymbolId>, ctx: Ctx) -> bool {
        let Some(m) = meth else { return false };
        let flags = self.u.symbol(m).flags;
        !([GIVEN, IMPLICIT, EXTENSION].into_iter().any(|f| flags.has(f))
            || self.u.by_name(formal).is_some()
            || self.types().direct_class(formal).is_some_and(|c| self.u.is_module_class(c)))
            && self.derives_nothing(ctx)
    }

    /// Determines whether `typeCheckErrors` may list dotty's message for the search of `formal`,
    /// fully defined, which `suppliers` do not supply, for `tree` in `ctx`: listed where none may
    /// but an implicit of an object dotty's message suggests to import, with the addendum
    /// `import_suggestion_addendum` determines; unlisted where that refuses, where an implicit of
    /// `ctx` may be converted to `formal` while one is suggested, or an implicit may fit, but for
    /// the bounds of its type parameters while one is suggested only unless `none_fits`.
    pub fn unsupplied_listing(
        &mut self,
        formal: TypeId,
        suppliers: Suppliers,
        (tree, ctx): (TNodeId, Ctx),
    ) -> Listing {
        let Some(c) = self.searched_class(formal).filter(|_| suppliers.found.is_empty()) else {
            return Listing::Unlisted;
        };
        let at = self.tpd.span(tree);
        let unfit = match suppliers.suggested {
            true => !suppliers.convertible && self.none_fits(&suppliers.bounded, formal, (at, ctx)),
            false => suppliers.bounded.is_empty(),
        };
        if !unfit {
            return Listing::Unlisted;
        }
        match self.import_suggestion_addendum((formal, c), (at, ctx), suppliers.seen) {
            Some(a) if a.is_empty() || !suppliers.convertible => Listing::Listed(a),
            _ => Listing::Unlisted,
        }
    }

    /// Whether no candidate of the context or of the implicit scope among `bounded` has a type
    /// that fits `formal` at `at` in `ctx`, as `genericMapWrites[V, M[A, B] <: Map[A, B]]:
    /// OWrites[M[String, V]]` for `OWrites[Int]`: dotty never tries those and words its message
    /// as if they were not there.
    fn none_fits(&mut self, bounded: &[SymbolId], formal: TypeId, (at, ctx): (Span, Ctx)) -> bool {
        let Ok(visible) = self.contextual_implicits(ctx, &mut |_, _| true) else { return false };
        let Ok(scope) = self.implicit_scope(formal) else { return false };
        let candidates: Vec<Candidate> =
            visible.into_iter().flatten().chain(scope).filter(|c| bounded.contains(&c.sym)).collect();
        candidates.into_iter().all(|c| self.candidate_passes((formal, c), (at, ctx), true) == Some(false))
    }
}
