//! The runs of a macro expansion: each implicit search the macro makes is answered by the typer
//! and the run parked in it resumed, or, where a run cannot park, run again (ADR 0156).

use super::macros::{Expanded, MacroCall, MacroError};
use super::{Inlining, Unsupported};

/// The implicit searches of one expansion whose run cannot park, each a run of the macro.
const MAX_SEARCHES: usize = 64;

impl Inlining<'_> {
    /// Runs the expansion of `call` until it returns, answering the implicit searches and
    /// questions of sealed children it makes; `MacroError::Search` once a macro whose run cannot
    /// park (in the browser build, a search off the macro's main thread) made `MAX_SEARCHES` of
    /// them. A question the typer refuses refuses the expansion, its parked run given up.
    pub fn run_macro(&mut self, call: &mut MacroCall) -> Result<Result<Expanded, MacroError>, Unsupported> {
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
