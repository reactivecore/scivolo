//! Macro runs parked in a question to the typer: resumed with its answer or given up
//! (ADR 0156).

use crate::VmMacros;
use crate::host::Host;
use typer::inlining::{Annotations, Asked, Expanded, Lent, MacroError, Question};
use vm::QuoteHost;

impl VmMacros<'_> {
    /// Resumes the run of a call parked in the question `asked` answers last, if one is, with the
    /// tables of `lent` and, once a definition is completed, `annotations`, and answers as
    /// `expand` does; with `asked.abandon` gives it up, and the runs parked inside it, and answers
    /// `Aborted` without reports, so that the refusal of the question is the one reported. `None`
    /// where no run is parked or the answer is not new: the call then runs from its start.
    pub fn resume(
        &mut self,
        lent: &mut Lent<'_>,
        (asked, annotations): (&Asked, &Annotations),
    ) -> Option<Result<Expanded, MacroError>> {
        let run = asked.parked?;
        let given_up = || asked.abandon.then(|| Err(MacroError::Aborted(Vec::new())));
        if !self.vm.is_parked(run.0) {
            return given_up();
        }
        while let Some((host, parked)) = self.vm.pop_parked() {
            let target = parked.number() == run.0;
            let mut host = self.lend(lent, host);
            let new = target && !asked.abandon && host.typer.searched.len() + 1 == asked.answered.len();
            if new {
                host.typer.searched.extend(asked.answered.last().cloned());
            }
            if new && !matches!(asked.answered.last(), Some((Question::Implicit(_), _))) {
                host.typer.annotations = annotations.clone();
            }
            let annotating = host.annotating;
            let (host, result) = self.vm.resume_macro(host, parked, !new);
            let lent = (&mut *lent.0, &mut *lent.1, &mut *lent.2, &mut *lent.3);
            if new {
                let returned = |n| if annotating { Vec::new() } else { vec![n] };
                return Some(self.finish(lent, host, result.map(returned)));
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
