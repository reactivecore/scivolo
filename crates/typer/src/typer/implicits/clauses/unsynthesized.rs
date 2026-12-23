// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Missing implicit arguments of the types the compiler answers itself: a mirror it fails to
//! synthesize (dotty's `SynthesisFailure`), a `NotGiven[X]` where an `X` exists.

use super::super::super::Typer;
use super::super::not_given::{negation_exists, not_given_arg};
use super::ImplicitClause;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::TypeId;

impl ImplicitClause {
    /// Words that no implicit supplies parameter `param` of type `formal`, a mirror the compiler
    /// fails to synthesize, with dotty's errors of the synthesis.
    pub fn unsynthesized(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let errors = t.mirror_failure(formal, self.at, self.ctx)?;
        let (place, shown) = (self.place(t, param)?, t.message_text(formal)?);
        Some(format!(
            "No given instance of type {shown} was found for {place}. \
             Failed to synthesize an instance of type {shown}:{}",
            listed(&errors)
        ))
    }

    /// Words that no implicit supplies parameter `param` of type `NotGiven[X]` as an implicit of
    /// type `X` exists.
    pub fn negation_found(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let negated = not_given_arg(&mut t.types(), formal)?;
        if !t.is_fully_defined(formal) || negation_exists(t, negated, self.at, self.ctx, 1) != Ok(true) {
            return None;
        }
        let place = self.place(t, param)?;
        self.not_found_text(t, param, formal, &place)
    }
}

/// Determines dotty's text for `summonInline[formal]` at `at` in `ctx` that found nothing, a
/// mirror the compiler fails to synthesize, with dotty's errors of the synthesis.
pub fn summoned_unsynthesized_text(t: &mut Typer<'_>, formal: TypeId, at: Span, ctx: Ctx) -> Option<String> {
    let errors = t.mirror_failure(formal, at, ctx)?;
    let shown = t.message_text(formal)?;
    Some(format!(
        "No given instance of type {shown} was found. Failed to synthesize an instance of type {shown}:{}",
        listed(&errors)
    ))
}

/// The errors of a failed synthesis after its headline: one on the same line, else one per line.
fn listed(errors: &[String]) -> String {
    match errors {
        [one] => format!(" {one}"),
        _ => errors.iter().map(|e| format!("\n\t* {e}")).collect(),
    }
}
