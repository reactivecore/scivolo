//! Implicit searches whose every candidate fails: on its own first implicit argument, or on the
//! bounds of its type parameters.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::tags::{INLINE, MACRO};
use tasty::{TypeId, TypeVars};

impl Typer<'_> {
    /// Whether the search of `summonInline[formal]` at `at` in `ctx` fails although implicits fit
    /// `formal`, in a unit and `typeChecks` code that derive no instance: `formal` is a fully
    /// defined class type the search answers by candidates alone (`searched_class`), no implicit
    /// value of `ctx` may be converted to it, and each implicit that may supply it fits only with
    /// a type argument outside its bounds (`Suppliers::bounded`) or takes a first implicit argument
    /// that `arg_fails`, as Tapir's `derivedSchema[T](implicit d: Derived[Schema[T]])` for
    /// `Schema[Unknown]`.
    pub fn summon_fails(&mut self, formal: TypeId, at: Span, ctx: Ctx) -> bool {
        if !self.derives_nothing() || self.u.by_name(formal).is_some() || !self.is_fully_defined(formal) {
            return false;
        }
        let Some(c) = self.searched_class(formal) else { return false };
        let Some(suppliers) = self.suppliers(formal, c, ctx) else { return false };
        !suppliers.convertible
            && suppliers.found.into_iter().all(|(s, _)| {
                let mark = self.constraint.mark();
                let applied = self.applied_candidate(s, formal);
                let fails = applied.is_some_and(|a| self.arg_fails(a.first, at, ctx));
                self.constraint.rollback(mark);
                fails
            })
    }

    /// Whether dotty's `I found:` note for the failed search of `summonInline[formal]` in `ctx`
    /// cannot be rebuilt and its message has no other addendum: an inline method is among the
    /// implicits dotty tries, as Tapir's `derivedEnumerationValue[T <: Enumeration#Value]`, whose
    /// failure dotty sizes by its expansion, and dotty suggests no import.
    pub fn found_note_unknown(&mut self, formal: TypeId, ctx: Ctx) -> bool {
        let Some(c) = self.searched_class(formal) else { return false };
        let Some(suppliers) = self.suppliers(formal, c, ctx) else { return false };
        let mut tried = suppliers.found.iter().map(|&(s, _)| s).chain(suppliers.bounded.iter().copied());
        !suppliers.suggested && tried.any(|s| self.u.symbol(s).flags.has(INLINE))
    }

    /// Whether the search of implicit argument `arg`, fully defined, fails at `at` in `ctx`: no
    /// implicit can supply it (`unsuppliable_nested`), or each implicit that may supply it is a
    /// macro, none of which an implicit of `ctx` may be converted to, and the search fails by
    /// their expansions, as Tapir's `IsUnionOf.derived[String, Unknown]` aborts.
    fn arg_fails(&mut self, arg: TypeId, at: Span, ctx: Ctx) -> bool {
        if !self.is_fully_defined(arg) || self.u.by_name(arg).is_some() {
            return false;
        }
        if self.unsuppliable_nested(arg, ctx) {
            return true;
        }
        let Some(c) = self.searched_class(arg) else { return false };
        let Some(suppliers) = self.suppliers(arg, c, ctx) else { return false };
        let macros = suppliers.found.iter().all(|&(s, _)| self.u.symbol(s).flags.has(MACRO));
        macros && !suppliers.convertible && matches!(self.implicit_exists(arg, at, ctx, 1), Ok(false))
    }
}
