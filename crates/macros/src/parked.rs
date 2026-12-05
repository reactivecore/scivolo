//! Macro runs parked in an implicit search: resumed with the typer's answer or given up
//! (ADR 0156).

use crate::VmMacros;
use crate::host::Host;
use typer::inlining::{Expanded, Lent, MacroCall, MacroError, ParkedRun};
use vm::QuoteHost;

/// The refusal of an expansion whose parked run is given up.
const GIVEN_UP: &str = "a macro expansion given up in an implicit search";

impl VmMacros<'_> {
    /// Resumes run `run` of `call`, parked in the search `call.searched` answers last, with the
    /// tables of `lent`, and answers as `expand` does; with `call.abandon` gives it up, and the
    /// runs parked inside it, and refuses the expansion. `None` where `run` is not parked or the
    /// answer is not new: the call then runs from its start.
    pub fn resume(
        &mut self,
        lent: &mut Lent<'_>,
        call: &MacroCall,
        run: ParkedRun,
    ) -> Option<Result<Expanded, MacroError>> {
        let given_up = || call.abandon.then(|| Err(MacroError::Unsupported(GIVEN_UP.into())));
        if !self.vm.is_parked(run.0) {
            return given_up();
        }
        while let Some((host, parked)) = self.vm.pop_parked() {
            let target = parked.number() == run.0;
            let mut host = self.lend(lent, host);
            let new = target && !call.abandon && host.typer.searched.len() + 1 == call.searched.len();
            if new {
                host.typer.searched.extend(call.searched.last().cloned());
            }
            let (host, result) = self.vm.resume_macro(host, parked, !new);
            let lent = (&mut *lent.0, &mut *lent.1, &mut *lent.2, &mut *lent.3);
            if new {
                return Some(self.finish(lent, host, result.map(|r| vec![r])));
            }
            self.hand_back(lent, host);
            self.vm.take_unsupported();
            if target {
                break;
            }
        }
        given_up()
    }

    /// Lends the tables of `lent` and the sources to parked `host`.
    fn lend(&mut self, lent: &mut Lent<'_>, host: Box<dyn QuoteHost>) -> Box<Host> {
        let mut host = as_host(host);
        host.restore((&mut *lent.0, &mut *lent.1, &mut *lent.2));
        host.fresh = std::mem::take(lent.3);
        host.sources = std::mem::take(&mut self.sources);
        host
    }

    /// Hands the tables and sources `host` holds back to `lent` and the runner.
    pub fn hand_back(&mut self, lent: Lent<'_>, host: Box<dyn QuoteHost>) -> Box<Host> {
        let mut host = as_host(host);
        host.restore((lent.0, lent.1, lent.2));
        *lent.3 = std::mem::take(&mut host.fresh);
        self.sources = std::mem::take(&mut host.sources);
        host
    }
}

/// The host of a macro run, which the VM holds as a `QuoteHost`.
fn as_host(host: Box<dyn QuoteHost>) -> Box<Host> {
    (host as Box<dyn std::any::Any>).downcast().expect("the macro's host")
}
