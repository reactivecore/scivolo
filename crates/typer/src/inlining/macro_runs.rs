//! The runs of a macro expansion: each question the macro asks is answered by the typer and the
//! run parked in it resumed, or, where a run cannot park, run again (ADR 0156).

use super::macros::{AnnotationCall, Expanded, MacroCall, MacroError};
use super::{Asked, Host, Inlining, Lent, Unsupported};

/// The questions of one expansion whose run cannot park, each a run of the macro.
const MAX_SEARCHES: usize = 64;

/// A call the typer's host expands in runs.
trait Expandable {
    fn asked(&mut self) -> &mut Asked;
    fn run(&self, host: &mut dyn Host, lent: Lent<'_>) -> Result<Expanded, MacroError>;
}

impl Expandable for MacroCall {
    fn asked(&mut self) -> &mut Asked {
        &mut self.asked
    }

    fn run(&self, host: &mut dyn Host, lent: Lent<'_>) -> Result<Expanded, MacroError> {
        host.expand_macro(lent, self)
    }
}

impl Expandable for AnnotationCall {
    fn asked(&mut self) -> &mut Asked {
        &mut self.asked
    }

    fn run(&self, host: &mut dyn Host, lent: Lent<'_>) -> Result<Expanded, MacroError> {
        host.expand_annotation(lent, self)
    }
}

impl Inlining<'_> {
    /// Runs the expansion of `call` until it returns, answering the questions it asks;
    /// `MacroError::Search` once a macro whose run cannot park (in the browser build, a question
    /// off the macro's main thread) asked `MAX_SEARCHES` of them. A question the typer refuses
    /// refuses the expansion, its parked run given up.
    pub fn run_macro(&mut self, call: &mut MacroCall) -> Result<Result<Expanded, MacroError>, Unsupported> {
        self.run_asking(call)
    }

    /// Runs macro annotation `call` as `run_macro` does, outside any inline call.
    pub fn run_annotation(
        &mut self,
        call: &mut AnnotationCall,
    ) -> Result<Result<Expanded, MacroError>, Unsupported> {
        let outer = (self.ctx.take(), std::mem::replace(&mut self.outermost_span, call.span));
        let expanded = self.run_asking(call);
        (self.ctx, self.outermost_span) = outer;
        expanded
    }

    fn run_asking(
        &mut self,
        call: &mut impl Expandable,
    ) -> Result<Result<Expanded, MacroError>, Unsupported> {
        loop {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            match call.run(self.host, lent) {
                Err(MacroError::Search(question, parked))
                    if parked.is_some() || call.asked().answered.len() < MAX_SEARCHES =>
                {
                    call.asked().parked = parked;
                    match self.answer(&question) {
                        Ok(answer) => call.asked().answered.push((question, answer)),
                        Err(refused) => {
                            self.abandon(call);
                            return Err(refused);
                        }
                    }
                }
                expanded => return Ok(expanded),
            }
        }
    }

    /// Gives up the run of `call` parked in a question, if one is.
    fn abandon(&mut self, call: &mut impl Expandable) {
        if call.asked().parked.is_none() {
            return;
        }
        call.asked().abandon = true;
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let _given_up = call.run(self.host, lent);
    }
}
