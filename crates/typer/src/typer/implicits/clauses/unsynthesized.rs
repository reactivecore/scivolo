// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Missing implicit arguments of the types the compiler answers itself: a mirror it fails to
//! synthesize (dotty's `SynthesisFailure`), a `NotGiven[X]` where an `X` exists.

use super::super::super::{Typer, errors};
use super::super::not_given::not_given_arg;
use super::ImplicitClause;
use crate::tpd::TNodeId;
use tasty::TypeId;

impl ImplicitClause {
    /// Reports that no implicit supplies parameter `param` of type `formal`, a mirror the compiler
    /// fails to synthesize, with dotty's errors of the synthesis, and returns an error tree.
    pub fn unsynthesized(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let errors = t.mirror_failure(formal, self.at, self.ctx)?;
        if !t.unsuppliable_but_synthesized(formal, (self.meth, self.tree), self.ctx) {
            return None;
        }
        let (place, shown) = (self.place(t, param)?, t.message_text(formal)?);
        let listed = match errors.len() {
            1 => format!(" {}", errors[0]),
            _ => errors.iter().map(|e| format!("\n\t* {e}")).collect(),
        };
        let text = format!(
            "No given instance of type {shown} was found for {place}. \
             Failed to synthesize an instance of type {shown}:{listed}"
        );
        self.reported(t, errors::missing_implicit(text))
    }

    /// Reports that no implicit supplies parameter `param` of type `NotGiven[X]` as an implicit
    /// of type `X` exists, and returns an error tree.
    pub fn negation_found(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let negated = not_given_arg(&mut t.types(), formal)?;
        if !t.searched_for_unsupplied(formal, (self.meth, self.tree), self.ctx)
            || t.implicit_exists(negated, self.at, self.ctx, 1) != Ok(true)
        {
            return None;
        }
        let place = self.place(t, param)?;
        let text = self.not_found_text(t, param, formal, &place)?;
        self.reported_search(t, formal, errors::missing_implicit(text))
    }
}
