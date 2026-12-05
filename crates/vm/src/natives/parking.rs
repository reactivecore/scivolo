//! Macro expansions parked in an implicit search: the main thread suspended while the typer
//! answers the search, then resumed with the answer or given up (ADR 0156).

use super::quotes::{MacroArg, QuoteHost};
use crate::interp::Flow;
use crate::threads::ThreadId;
use crate::{Vm, VmError};

/// The state of one macro expansion, which it keeps while parked.
#[derive(Default)]
pub struct Expansion {
    pub args: Vec<MacroArg>,
    /// Its number, which `QuoteHost.expansion` answers.
    pub number: u32,
    /// The first unsupported feature it met, caught or not.
    pub unsupported: Option<String>,
    /// The modules whose construction failed in it.
    pub failed_modules: Vec<nir::GlobalId>,
    /// The number of the expression it returned.
    pub result: std::rc::Rc<std::cell::Cell<u32>>,
    /// Whether its main thread may park in an implicit search.
    pub can_park: bool,
}

/// A macro expansion whose main thread is parked in an implicit search.
pub struct ParkedMacro {
    thread: ThreadId,
    expansion: Expansion,
}

impl ParkedMacro {
    /// Gets the number of the expansion, which no other expansion of the VM has.
    pub fn number(&self) -> u32 {
        self.expansion.number
    }
}

/// The macro expansions parked in an implicit search.
#[derive(Default)]
pub struct Parking {
    /// The expansion whose run just returned parked.
    parked: Option<ParkedMacro>,
    /// The expansions parked while the typer answers their search, with their hosts, innermost
    /// last.
    waiting: Vec<(Box<dyn QuoteHost>, ParkedMacro)>,
    /// Whether the expansion resumed is given up.
    cancelled: bool,
    /// How many times an expansion parked.
    parks: u32,
}

impl Vm {
    /// Parks the main thread of the running expansion in an implicit search until `resume_macro`:
    /// `true` once resumed with the answer; `false` where it cannot park (in portable mode, on
    /// another thread, in a macro annotation); a `VmError::Cancelled` unwinding once given up.
    pub fn park_macro(&mut self) -> Flow<bool> {
        if !self.quotes.current.can_park {
            return Ok(false);
        }
        let thread = self.threads.sched.current;
        let expansion = std::mem::take(&mut self.quotes.current);
        self.quotes.parking.parked = Some(ParkedMacro { thread, expansion });
        if !self.park_main_thread() {
            let parked = self.quotes.parking.parked.take().expect("the expansion parking");
            self.quotes.current = parked.expansion;
            return Ok(false);
        }
        self.quotes.parking.parks += 1;
        match std::mem::take(&mut self.quotes.parking.cancelled) {
            true => Err(VmError::Cancelled.into()),
            false => Ok(true),
        }
    }

    /// Takes the expansion whose run just returned parked in an implicit search.
    pub fn take_parked(&mut self) -> Option<ParkedMacro> {
        self.quotes.parking.parked.take()
    }

    /// Keeps parked expansion `parked` with its `host` while the typer answers its search.
    pub fn push_parked(&mut self, host: Box<dyn QuoteHost>, parked: ParkedMacro) {
        self.quotes.parking.waiting.push((host, parked));
    }

    /// Whether expansion `number` is parked.
    pub fn is_parked(&self, number: u32) -> bool {
        self.quotes.parking.waiting.iter().any(|(_, p)| p.number() == number)
    }

    /// Takes the innermost parked expansion with its host.
    pub fn pop_parked(&mut self) -> Option<(Box<dyn QuoteHost>, ParkedMacro)> {
        self.quotes.parking.waiting.pop()
    }

    /// Counts the times an expansion parked.
    pub fn macro_parks(&self) -> u32 {
        self.quotes.parking.parks
    }

    /// Resumes parked expansion `parked` with `host`, which holds the answer to its search, until
    /// it returns or parks again; with `cancel` it is given up instead, its thread unwinding
    /// without `catch` or `finally`. Answers as `expand_macro` does.
    pub fn resume_macro(
        &mut self,
        host: Box<dyn QuoteHost>,
        parked: ParkedMacro,
        cancel: bool,
    ) -> (Box<dyn QuoteHost>, Result<u32, VmError>) {
        let ParkedMacro { thread, expansion } = parked;
        let out = expansion.result.clone();
        self.quotes.current = expansion;
        self.quotes.host = Some(host);
        self.quotes.parking.cancelled = cancel;
        let run = self.resume_main_thread(thread);
        let host = self.quotes.host.take().expect("the quote host of the macro expansion");
        (host, run.map(|()| out.get()))
    }
}
