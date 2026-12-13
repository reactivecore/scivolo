//! Implicit searches whose every candidate fails: on its own first implicit argument, or on the
//! bounds of its type parameters.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::tags::{INLINE, MACRO};
use tasty::{TypeId, TypeVars};

/// Where an implicit search runs whose failure is reported.
#[derive(Clone, Copy)]
pub struct SearchSite {
    /// The context of the search.
    pub ctx: Ctx,
    /// Whether the search is in the code of `typeChecks`.
    pub checked: bool,
    /// Whether the search runs after dotty's typer (`ctx.isAfterTyper`), as in the expansion of a
    /// call of a non-transparent inline method in its inlining phase, where dotty's message notes
    /// no implicit that may be converted to the searched type.
    pub after_typer: bool,
}

impl From<Ctx> for SearchSite {
    fn from(ctx: Ctx) -> Self {
        SearchSite { ctx, checked: false, after_typer: false }
    }
}

impl Typer<'_> {
    /// Whether the search of `summonInline[formal]` at `at` from `site` fails although implicits
    /// fit `formal`, in a unit and `typeChecks` code that derive no instance: `formal` is a fully
    /// defined class type the search answers by candidates alone (`searched_class`), no implicit
    /// value of the context may be converted to it, and each implicit that may supply it fits only
    /// with a type argument outside its bounds (`Suppliers::bounded`) or takes a first implicit
    /// argument that `arg_fails`, as Tapir's `derivedSchema[T](implicit d: Derived[Schema[T]])`
    /// for `Schema[Unknown]`.
    pub fn summon_fails(&mut self, formal: TypeId, at: Span, site: SearchSite) -> bool {
        let ctx = site.ctx;
        if !self.derives_nothing(ctx) || self.u.by_name(formal).is_some() || !self.is_fully_defined(formal) {
            return false;
        }
        let Some(suppliers) = self.suppliers_of(formal, site) else { return false };
        !suppliers.convertible
            && suppliers.found.into_iter().all(|(s, _)| {
                let mark = self.constraint.mark();
                let applied = self.applied_candidate(s, formal);
                let fails = applied.is_some_and(|a| self.arg_fails(a.first, at, site));
                self.constraint.rollback(mark);
                fails
            })
    }

    /// Whether dotty's `I found:` note for the failed search of `summonInline[formal]` from `site`
    /// cannot be rebuilt and its message has no other addendum: an inline method that fits but for
    /// its bounds is among the implicits dotty tries, as Tapir's
    /// `derivedEnumerationValue[T <: Enumeration#Value]`, whose failure dotty sizes by its
    /// expansion, and dotty suggests no import.
    pub fn found_note_unknown(&mut self, formal: TypeId, site: SearchSite) -> bool {
        let Some(suppliers) = self.suppliers_of(formal, site) else { return false };
        !suppliers.suggested && suppliers.bounded.iter().any(|&s| self.u.symbol(s).flags.has(INLINE))
    }

    /// Whether no implicit can supply `formal`, searched by `summonInline` from `site`, as
    /// `unsuppliable` decides, where no `derives` clause may give an implicit.
    pub fn summon_unsupplied(&mut self, formal: TypeId, site: SearchSite) -> bool {
        self.derives_nothing(site.ctx) && self.unsuppliable(formal, site)
    }

    /// Whether no implicit can supply `formal`, a fully defined type searched from `site` as an
    /// argument of an implicit or by `summonInline`: none may have its type (`suppliers`) nor be
    /// converted to it.
    pub fn unsuppliable(&mut self, formal: TypeId, site: SearchSite) -> bool {
        self.u.by_name(formal).is_none()
            && self.is_fully_defined(formal)
            && self.suppliers_of(formal, site).is_some_and(|s| s.is_empty())
    }

    /// Whether the search of implicit argument `arg`, fully defined, fails at `at` from `site`: no
    /// implicit can supply it (`Suppliers::is_empty`), or each implicit that may supply it is a
    /// macro, none of which an implicit of the context may be converted to, and the search fails
    /// by their expansions, as Tapir's `IsUnionOf.derived[String, Unknown]` aborts.
    fn arg_fails(&mut self, arg: TypeId, at: Span, site: SearchSite) -> bool {
        if !self.is_fully_defined(arg) || self.u.by_name(arg).is_some() {
            return false;
        }
        let Some(suppliers) = self.suppliers_of(arg, site) else { return false };
        if suppliers.is_empty() {
            return true;
        }
        let macros = suppliers.found.iter().all(|&(s, _)| self.u.symbol(s).flags.has(MACRO));
        macros && !suppliers.convertible && matches!(self.implicit_exists(arg, at, site.ctx, 1), Ok(false))
    }
}
