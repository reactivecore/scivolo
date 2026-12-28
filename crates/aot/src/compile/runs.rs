//! The runs of a compile: its sources, then the files suspended for the macros they define.

use super::Request;
use super::macro_vm::MacroVm;
use super::outputs::{self, Outputs};
use crate::R;
use crate::frontend::Unit;
use jvmgen::macro_vm::EarlierTasty;
use jvmgen::suspended::{self, Learned};
use lower::{Backend, FileRefusal, Isolated, Options, Refusal, driver};
use macros::{Settings, VmMacros};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use syntax::ast::Span;
use syntax::source::SourceFile;
use tasty::Universe;

/// What a compile of a unit makes: its files, warnings and refusals, whether the unit is refused
/// as a whole, whether a later run read the files of an earlier one, and what the typer found for
/// Zinc and SemanticDB.
pub struct Compiled {
    pub isolated: Isolated<Outputs>,
    pub whole: bool,
    pub later_runs: bool,
    pub learned: Learned,
}

impl Compiled {
    /// Refuses the run for each class whose TASTy the frontend could not pickle.
    pub fn refuse_unpickled(&mut self) {
        let unpickled = self.isolated.out.lowered.unpickled.iter();
        let refusals = unpickled.map(|why| Refusal::new(format!("no TASTy: {why}")));
        let refused = refusals.map(|refusal| FileRefusal { file: String::new(), refusal, typing: 1 });
        self.isolated.refused.extend(refused);
    }
}

/// Lists the class path the sources are typed against: the library as `libs::image` holds it,
/// `request.jars`, Scala's library, javalib's TASTy and the JDK's declarations, then the
/// directories of earlier compiles.
pub fn typing_classpath(request: &Request) -> Vec<PathBuf> {
    let mut jars = request.jars.to_vec();
    jars.extend(libs::scala_library().ok());
    jars.extend([libs::JAVALIB_TASTY_JAR, libs::JDK_DECLARATIONS_JAR].map(libs::checked_in));
    jars.extend(request.dirs.iter().cloned());
    jars
}

/// Compiles `unit` with `options` against class path `jars`, as `request` asks, leaving out the
/// files the frontend refuses and those that need them; its macro calls run in a VM over `image`
/// and the NIR of `request.dirs`, those of macros the unit defines in a later run
/// (`suspended::compile`), which sees the files of the earlier ones before the class path. The
/// first run is typed in `opened`, a universe of the class path.
pub fn compile(
    unit: &Unit,
    (image, opened): (&'static libimage::Image, Universe),
    (options, request): (&Options, &Request),
    jars: &[PathBuf],
) -> R<Compiled> {
    let mut cfg = options.config;
    cfg.zinc = request.zinc_api;
    cfg.semanticdb = options.semanticdb.is_some();
    let mut first = Some(opened);
    let mut open = |earlier: &[PathBuf]| {
        let mut u = first.take().unwrap_or_else(|| {
            Universe::open(&[earlier, jars].concat())
                .unwrap_or_else(|e| panic!("opening the class path: {e:?}"))
        });
        u.set_java_release(options.java_output_version);
        if !earlier.is_empty() {
            u.set_earlier_run_entry(0);
        }
        u
    };

    let classpath = vm::Classpath::with_image(request.dirs, image).map_err(|e| e.to_string())?;
    let mut vm = vm::Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
    let sources = unit.files.iter().map(|f| SourceFile::new(f.name.clone(), f.text.clone())).collect();
    let settings = Settings { quirks: unit.quirks, ..options.macros.clone() };
    let macros = VmMacros { vm: &mut vm, sources, settings };
    let mut runner = MacroVm { macros, jars: request.jars, later: false, earlier: EarlierTasty::default() };

    let zinc = request.zinc_api;
    let mut generate = |l: &mut lower::Lower, root, pickles| {
        lower::refusing_panics(Span::NONE, "this unit", || outputs::generate(l, root, pickles, zinc))
    };
    let generate = &mut generate as &mut suspended::Generate<'_, Outputs>;
    let backend = (Backend::NativeWithTasty, generate);
    let output = (request.out, options.threads(None));
    let compiled = catch_unwind(AssertUnwindSafe(|| {
        suspended::compile(&mut open, &unit.files, (cfg, backend), &mut runner, output)
    }));
    let compiled = compiled.map_err(|p| lower::output::panicked(p.as_ref()))?;
    let whole = compiled.is_err();
    let (isolated, learned) = compiled.unwrap_or_else(|r| (driver::refused_whole(r), Default::default()));
    Ok(Compiled { isolated, whole, later_runs: runner.later, learned })
}
