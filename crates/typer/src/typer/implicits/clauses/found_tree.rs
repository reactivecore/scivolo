//! The `implicitNotFound` text of a missing argument without its arguments, and the `NotGiven`
//! arguments dotty's `I found:` shows missing.

use super::super::super::Typer;
use super::super::not_given::{self, not_given_arg};
use super::ImplicitClause;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::TypeId;

impl ImplicitClause {
    /// Determines the `implicitNotFound` text without arguments dotty reports for parameter
    /// `param` of type `formal`, of the parameter or else of the type; `None` for none.
    pub fn custom_text(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        self.not_found_text_shown(t, (param, ""), formal, |_| None)
    }
}

/// Whether `formal` is `NotGiven[X]` with `X` fully defined and an implicit of `ctx` supplies an
/// `X` at `at`.
pub fn negated_given_exists(t: &mut Typer<'_>, formal: TypeId, at: Option<Span>, ctx: Ctx) -> bool {
    let Some(at) = at else { return false };
    let Some(negated) = not_given_arg(&mut t.types(), formal) else { return false };
    t.is_fully_defined(negated) && not_given::negation_exists(t, negated, at, ctx, 1) == Ok(true)
}
