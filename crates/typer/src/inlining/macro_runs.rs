//! The runs of a macro expansion: each implicit search the macro makes is answered by the typer
//! and the run parked in it resumed, or, where a run cannot park, run again (ADR 0156).

use super::macros::{Expanded, MacroCall, MacroError};
use super::{Inlining, Unsupported};
use tasty::OpaqueView;

/// The implicit searches of one expansion whose run cannot park, each a run of the macro.
const MAX_SEARCHES: usize = 64;

impl Inlining<'_> {
    /// Runs the expansion of `call` until it returns, answering the implicit searches and
    /// questions of sealed children it makes; `MacroError::Search` once a macro whose run cannot
    /// park (in the browser build, a search off the macro's main thread) made `MAX_SEARCHES` of
    /// them. A question the typer refuses refuses the expansion, its parked run given up. The types
    /// the macro compares are compared in the owner of `call`, which sees the opaque types of the
    /// objects around it through their paths (dotty's `Splicer.splice`), and from anywhere those named
    /// through the `this` of their owner, as `typeSymbol.typeRef` does.
    pub fn run_macro(&mut self, call: &mut MacroCall) -> Result<Result<Expanded, MacroError>, Unsupported> {
        let outer = self.u.set_opaque_view(OpaqueView::of_expansion(call.owner));
        let expanded = self.run_answering(call);
        self.u.set_opaque_view(outer);
        expanded
    }

    /// Runs the expansion of `call` as `run_macro` does, in the comparison owner set.
    fn run_answering(&mut self, call: &mut MacroCall) -> Result<Result<Expanded, MacroError>, Unsupported> {
        loop {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            match self.host.expand_macro(lent, call) {
                Err(MacroError::Search(asked, parked))
                    if parked.is_some() || call.searched.len() < MAX_SEARCHES =>
                {
                    call.parked = parked;
                    match self.answer(&asked) {
                        Ok(answer) => call.searched.push((asked, answer)),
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

    /// Gives up the run of `call` parked in a search, if one is.
    fn abandon(&mut self, call: &mut MacroCall) {
        if call.parked.is_none() {
            return;
        }
        call.abandon = true;
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let _given_up = self.host.expand_macro(lent, call);
    }
}
