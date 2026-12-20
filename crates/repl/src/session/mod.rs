//! A REPL session: one universe of symbols and one VM across the inputs, each input compiled
//! into wrapper object `rs$line$<N>` and run.

mod command;
mod complete;
mod load;
mod run;

use crate::earlier::{self, Earlier};
use crate::input::{self, Input, Parsed};
use crate::{import_text, imports, line_names, render, report, wrap};
use libimage::Image;
use lower::TyperUnits;
use run::Unit;
use std::panic::{AssertUnwindSafe, catch_unwind};
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use syntax::source::SourceFile;
use tasty::Universe;
use typer::inlining::Macros;
use typer::tpd::TNodeId;
use typer::{Fallback, Typed};
use vm::{Vm, VmError};

const RESETTING: &str = "Resetting REPL state.";

/// A compiled input: a unit to run, a file to load (run outside the guard against compiler
/// panics), or the lines it prints.
pub enum Compiled {
    Unit(Unit),
    Load(String),
    Lines(Vec<String>),
}

pub struct Session {
    vm: Vm,
    image: &'static Image,
    u: Universe,
    units: TyperUnits,
    names: Names,
    fresh: FreshNames,
    /// The index of the last wrapper object; it grows across resets.
    line: u32,
    /// `line` at the last reset.
    base: u32,
    /// The next free `res` index.
    res: u32,
    /// The earlier inputs that ran.
    earlier: Vec<Earlier>,
    exit: Option<i32>,
    /// The columns values are wrapped at.
    width: i32,
    /// Whether definitions and their values go unprinted (`:silent`).
    quiet: bool,
    /// How many `:load` commands run, one inside the other.
    loading: u32,
}

/// Opens the universe of a session over the TASTy of `image`.
fn universe(image: &'static Image) -> Universe {
    let mut u = Universe::open_image(image);
    u.shows_repl_names = true;
    u
}

impl Session {
    /// A session running in `vm`, whose runtime is started here, over the TASTy of `image`,
    /// printing values in `width` columns.
    pub fn new(mut vm: Vm, image: &'static Image, width: i32) -> Result<Session, VmError> {
        vm.start_runtime("repl", &[])?;
        let (names, fresh) = (Names::default(), FreshNames::default());
        let (u, units) = (universe(image), TyperUnits::default());
        let (earlier, exit) = (Vec::new(), None);
        let (line, base, res, quiet, loading) = (0, 0, 0, false, 0);
        Ok(Session {
            vm,
            image,
            u,
            units,
            names,
            fresh,
            line,
            base,
            res,
            earlier,
            exit,
            width,
            quiet,
            loading,
        })
    }

    /// Forgets the definitions of all inputs; the VM keeps their code under names not reused.
    pub fn reset(&mut self) {
        self.u = universe(self.image);
        self.units = TyperUnits::default();
        self.names = Names::default();
        self.fresh = FreshNames::default();
        self.base = self.line;
        self.res = 0;
        self.earlier.clear();
        self.quiet = false;
    }

    /// Makes Ctrl-C stop the running input instead of ending the process.
    pub fn watch_interrupts(&mut self) -> Result<(), VmError> {
        self.vm.watch_interrupts()
    }

    /// The exit code an input ended the session with: 0 after `:quit`, `n` after `sys.exit(n)`.
    pub fn exit(&self) -> Option<i32> {
        self.exit
    }

    /// Ends the session: the runtime's shutdown runs queued tasks.
    pub fn shutdown(mut self) -> Result<(), VmError> {
        self.vm.shutdown()
    }

    /// Evaluates input `text`; the lines it prints, after what the program wrote to stdout and
    /// stderr where the VM keeps that (portable mode). A panic while compiling the input is
    /// reported as an internal error and resets the session; a panic while running it is passed
    /// on. A SIGINT from the start of the call on, also while compiling, stops the input.
    pub fn eval(&mut self, text: &str) -> Vec<String> {
        self.vm.clear_interrupts();
        let out = self.answer(text);
        let written: Vec<u8> = self.vm.take_output().into_iter().flat_map(|w| w.bytes).collect();
        let written = String::from_utf8_lossy(&written).lines().map(str::to_owned).collect::<Vec<_>>();
        let shown = out.iter().flat_map(|s| s.lines()).map(|l| line_names::shown(l, self.base));
        written.into_iter().chain(shown).collect()
    }

    /// What input `text` prints, wrapper objects named as the VM knows them.
    fn answer(&mut self, text: &str) -> Vec<String> {
        match catch_unwind(AssertUnwindSafe(|| self.compile(text))) {
            Ok(Compiled::Unit(unit)) => self.run(unit),
            Ok(Compiled::Load(path)) => self.load(&path),
            Ok(Compiled::Lines(out)) => out,
            Err(panic) => {
                self.reset();
                vec![report::internal(panic.as_ref()), RESETTING.to_owned()]
            }
        }
    }

    /// Compiles input `text`.
    fn compile(&mut self, text: &str) -> Compiled {
        let name = format!("{}{}", line_names::PREFIX, self.line + 1);
        match input::classify(&name, text, &mut self.names, &mut self.fresh, self.width as usize) {
            Input::Empty => Compiled::Lines(Vec::new()),
            Input::Command(c) => self.command(c),
            Input::Errors(errors) => Compiled::Lines(errors),
            Input::Stats(parsed) => self.lower(*parsed).map_or_else(Compiled::Lines, Compiled::Unit),
        }
    }

    /// Types and lowers the statements of one input.
    fn lower(&mut self, mut parsed: Parsed) -> Result<Unit, Vec<String>> {
        self.line += 1;
        let object = format!("{}{}", line_names::PREFIX, self.line);
        let module = tasty::module_class_name(&object);
        let (mut typed, template) = self.typed(&mut parsed, &object)?;
        let imports = imports::imports(&self.u, &typed, template, &parsed.source);
        let line = import_text::Line { typed: &typed, template, names: &self.names, source: &parsed.source };
        let shown = import_text::shown(&mut self.u, &line);
        let units = render::inferred_units(&mut self.u, &typed, template);
        let points = render::points(&typed, template);
        let defs = render::definitions(&mut self.u, &object, &units, &points);
        let defs = defs.into_iter().map(|d| (report::place(&parsed.source, d.point, false), d)).collect();
        let members = earlier::members(&mut self.u, &object);
        let (unit, names) = ((&mut typed, &mut self.units), (&mut self.names, &mut self.fresh));
        let lowered = lower::lower(&mut self.u, unit, names, &parsed.source);
        let files = lowered.map_err(|e| vec![report::unsupported(&e.what)])?;
        let earlier = Earlier { object, imports, shown, members };
        let (count, warnings) = report::warnings(&parsed.source, &parsed.diags, self.width as usize);
        let unit_res = render::results(&self.u, &units);
        Ok(Unit { module, files, defs, earlier, unit_res, count, warnings })
    }

    /// The statements of `parsed` typed as the body of wrapper object `object`, with the
    /// wrapper's template; the `res` index advances past them once they are wrapped.
    fn typed(&mut self, parsed: &mut Parsed, object: &str) -> Result<(Typed, TNodeId), Vec<String>> {
        let (names, fresh) = (&mut self.names, &mut self.fresh);
        let prelude = earlier::prelude(&self.earlier);
        let width = self.width as usize;
        let Some(wrapped) = wrap::wrap(parsed, (object, true), self.res, &prelude, names, fresh) else {
            return Err(parsed.errors(Diagnostics::default(), width));
        };
        self.res = wrapped.next_res;
        let cfg = parsed.cfg;
        let source = SourceFile::new(parsed.source.name.clone(), parsed.source.text.clone());
        let mut runner =
            macros::VmMacros { vm: &mut self.vm, sources: vec![source], settings: Default::default() };
        let macros = Some(&mut runner as &mut dyn Macros);
        let typed =
            self.units.type_unit(&mut self.u, &mut parsed.ast, (names, fresh), (wrapped.root, cfg), macros);
        let mut typed = match typed {
            Ok(typed) => typed,
            Err(Fallback::Errors(diags)) => return Err(parsed.errors(diags, width)),
            Err(Fallback::Unsupported { what, .. }) => return Err(vec![report::unsupported(&what)]),
        };
        parsed.diags.items.append(&mut typed.diags.items);
        match wrap::template(&self.u, &typed, &tasty::module_class_name(object)) {
            Some(template) => Ok((typed, template)),
            None => Err(vec![report::unsupported("a wrapper object without a template")]),
        }
    }
}
