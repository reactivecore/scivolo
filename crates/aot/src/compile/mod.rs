//! `scivolo-aot -d`: Scala sources to NIR and TASTy files in a directory, typed against the
//! library and the TASTy and NIR of earlier compiles, with the report build tools read
//! (`jvmgen::report`), as `scivolo-jvm` compiles for the JVM.

mod outputs;

use crate::R;
use crate::frontend::{Unit, check_semanticdb_root};
use jvmgen::report;
use lower::{Backend, FileRefusal, Isolated, Options, Refusal, driver};
use macros::{Settings, VmMacros};
use outputs::Outputs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use syntax::ast::Span;
use syntax::diag::{Diagnostics, Level};
use syntax::source::SourceFile;
use tasty::Universe;
use typer::sbt::Dependencies;
use typer::semanticdb::Occurrences;
use typer::timings::{Stage, Started};

/// A `-d` compile: the directory written, the library jars, the directories of TASTy and NIR
/// files of earlier compiles, the class path as `--cp` gave it, the report to write, whether it
/// holds what sbt's Zinc knows of the classes, and whether the time of each stage goes to stderr.
pub struct Request<'a> {
    pub out: &'a Path,
    pub jars: &'a [PathBuf],
    pub dirs: &'a [PathBuf],
    pub given: &'a [PathBuf],
    pub report: Option<&'a Path>,
    pub zinc_api: bool,
    pub timings: bool,
}

/// What a compile of a unit makes: its files, warnings and refusals, and what the typer found
/// for Zinc and SemanticDB.
struct Compiled {
    isolated: Isolated<Outputs>,
    whole: bool,
    dependencies: Dependencies,
    semanticdb: Vec<Occurrences>,
}

/// Compiles `unit` as `request` asks, its macro calls run in a VM over `image` and the NIR of
/// `request.dirs`: writes the NIR of its classes, the TASTy of its top-level classes and the
/// SemanticDB files its `-Xsemanticdb` asks for into `request.out`, and the report; determines
/// whether the sources are accepted. A file the frontend refuses, a class it cannot pickle and
/// fatal warnings refuse the run, which then writes no file but the report; its messages go to
/// stderr as `scivolo-jvm` prints them. Fails where the sources are refused as a whole.
pub fn run(unit: &Unit, image: &'static libimage::Image, request: &Request) -> R<bool> {
    let begun = Started::now();
    let options: Vec<&str> = unit.options.iter().map(String::as_str).collect();
    let checked = driver::checked_options_to_run(&options)?;
    if checked.semanticdb.is_some() {
        check_semanticdb_root(unit)?;
    }
    let jars = typing_classpath(request);
    let mut compiled = compile(unit, image, (&checked, request), &jars)?;
    compiled.refuse_unpickled();
    let warnings = checked.shown_warnings(std::mem::take(&mut compiled.isolated.diags));
    let warned = warnings.items.iter().any(|d| d.level == Level::Warning);
    let fatal = checked.fatal_refusal(&warnings).filter(|_| warned);
    let refused = &compiled.isolated.refused;
    let shown = driver::Refused {
        refused: if compiled.whole { &[] } else { refused },
        typings: 0,
        leave_out_refused: false,
    };
    driver::report(&shown, fatal, (&warnings, &unit.files))?;
    let accepted = refused.is_empty() && fatal.is_none();
    if let Some(path) = request.report {
        let entries = reported_entries(&jars, request.given);
        write_report(path, (unit, &compiled, &entries), (&warnings, fatal), accepted)?;
    }
    if let Some(r) = refused.first().filter(|_| compiled.whole) {
        return Err(r.refusal.one_line());
    }
    if !accepted {
        return Ok(false);
    }
    let start = Started::now();
    compiled.isolated.out.lowered.write(request.out)?;
    if let Some(settings) = &checked.semanticdb {
        let found = (std::mem::take(&mut compiled.semanticdb), &warnings);
        typer::semanticdb::write(&unit.files, &[], found, settings, request.out)?;
    }
    compiled.isolated.timings.add(Stage::Writing, start);
    if request.timings {
        compiled.isolated.timings.lines(begun.elapsed()).iter().for_each(|line| eprintln!("{line}"));
    }
    Ok(true)
}

impl Compiled {
    /// Refuses the run for each class whose TASTy the frontend could not pickle.
    fn refuse_unpickled(&mut self) {
        let unpickled = self.isolated.out.lowered.unpickled.iter();
        let refusals = unpickled.map(|why| Refusal::new(format!("no TASTy: {why}")));
        let refused = refusals.map(|refusal| FileRefusal { file: String::new(), refusal, typing: 1 });
        self.isolated.refused.extend(refused);
    }
}

/// Writes the report of `compiled`, a compile of `unit` against class path `jars`, to `path`:
/// its files if `accepted`, its refusals, `warnings` and error `fatal`.
fn write_report(
    path: &Path,
    (unit, compiled, jars): (&Unit, &Compiled, &[PathBuf]),
    (warnings, fatal): (&Diagnostics, Option<&str>),
    accepted: bool,
) -> R<()> {
    let products = if accepted { compiled.isolated.out.products() } else { Vec::new() };
    let given: Vec<&String> = unit.given.iter().collect();
    let run = report::Run {
        given: &given,
        sources: &unit.files,
        written: &products,
        refused: &compiled.isolated.refused,
        warnings: &warnings.items,
        deps: (&compiled.dependencies, jars),
        named_by_tasty: true,
    };
    report::write(path, &run, fatal)
}

/// Lists the entries of class path `jars` as the report names them: those of `given`, the class
/// path the build tool passed, by their paths; the libraries scivolo-aot brings itself by none, as
/// the JDK's classes, which change only with the distribution.
fn reported_entries(jars: &[PathBuf], given: &[PathBuf]) -> Vec<PathBuf> {
    jars.iter().map(|j| if given.contains(j) { j.clone() } else { PathBuf::new() }).collect()
}

/// Lists the class path the sources are typed against: the library as `libs::image` holds it,
/// `request.jars`, Scala's library, javalib's TASTy and the JDK's declarations, then the
/// directories of earlier compiles.
fn typing_classpath(request: &Request) -> Vec<PathBuf> {
    let mut jars = request.jars.to_vec();
    jars.extend(libs::scala_library().ok());
    jars.extend([libs::JAVALIB_TASTY_JAR, libs::JDK_DECLARATIONS_JAR].map(libs::checked_in));
    jars.extend(request.dirs.iter().cloned());
    jars
}

/// Compiles `unit` with `options` against class path `jars`, as `request` asks, leaving out the
/// files the frontend refuses and those that need them; its macro calls run in a VM over `image`
/// and the NIR of `request.dirs`.
fn compile(
    unit: &Unit,
    image: &'static libimage::Image,
    (options, request): (&Options, &Request),
    jars: &[PathBuf],
) -> R<Compiled> {
    let mut cfg = options.config;
    cfg.zinc = request.zinc_api;
    cfg.semanticdb = options.semanticdb.is_some();
    let opened = Universe::open(jars).map_err(|e| format!("opening the class path: {e:?}"))?;
    let mut first = Some(opened);
    let mut open =
        || first.take().unwrap_or_else(|| Universe::open(jars).expect("a class path opened before"));
    let classpath = vm::Classpath::with_image(request.dirs, image).map_err(|e| e.to_string())?;
    let mut vm = vm::Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
    let sources = unit.files.iter().map(|f| SourceFile::new(f.name.clone(), f.text.clone())).collect();
    let settings = Settings { quirks: unit.quirks, ..options.macros.clone() };
    let mut macros = VmMacros { vm: &mut vm, sources, settings };
    let (mut dependencies, mut semanticdb) = (Dependencies::default(), Vec::new());
    let zinc = request.zinc_api;
    let generate = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
        dependencies = std::mem::take(&mut pickles.dependencies);
        semanticdb = std::mem::take(&mut pickles.semanticdb);
        lower::refusing_panics(Span::NONE, "this unit", || outputs::generate(l, root, pickles, zinc))
    };
    let compiled = catch_unwind(AssertUnwindSafe(|| {
        let macros = Some(&mut macros as &mut dyn typer::inlining::Macros);
        lower::compile_isolated(&mut open, &unit.files, cfg, macros, (Backend::NativeWithTasty, generate))
    }));
    let compiled = compiled.map_err(|p| lower::output::panicked(p.as_ref()))?;
    let whole = compiled.is_err();
    let isolated = compiled.unwrap_or_else(driver::refused_whole);
    Ok(Compiled { isolated, whole, dependencies, semanticdb })
}
