//! Scala sources to NIR and TASTy files: `scivolo-aot -d` writes them into a directory, typed
//! against the library and the TASTy and NIR of earlier compiles, with the report build tools read
//! (`jvmgen::report`), as `scivolo-jvm` compiles for the JVM; an executable of several sources
//! compiles them the same way.

mod macro_vm;
mod outputs;
mod runs;

use crate::R;
use crate::frontend::{Unit, check_semanticdb_root};
use jvmgen::report;
use lower::{NirFile, Options, driver};
use runs::{Compiled, compile, typing_classpath};
use std::path::{Path, PathBuf};
use syntax::diag::{Diagnostics, Level};
use tasty::Universe;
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
    let opened = Universe::open(&jars).map_err(|e| format!("opening the class path: {e:?}"))?;
    let mut compiled = compile(unit, (image, opened), (&checked, request), &jars)?;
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
        let found = (std::mem::take(&mut compiled.learned.semanticdb), &warnings);
        typer::semanticdb::write(&unit.files, &[], found, settings, request.out)?;
    }
    compiled.isolated.timings.add(Stage::Writing, start);
    if request.timings {
        compiled.isolated.timings.lines(begun.elapsed()).iter().for_each(|line| eprintln!("{line}"));
    }
    Ok(true)
}

/// Compiles `unit` of several files with `options` against the library jars `jars` for an
/// executable, whose NIR goes to directory `classes`: the files that call macros the unit defines
/// in a later run than the others, whose TASTy they are typed against. Determines the NIR files
/// and warnings; fails with the refusals of all files refused, one per line. A class without TASTy
/// is refused only beside another refusal or if there was a later run, which may read it.
pub fn for_executable(
    unit: &Unit,
    image: &'static libimage::Image,
    (options, jars): (&Options, &[PathBuf]),
    classes: &Path,
) -> R<(Vec<NirFile>, Diagnostics)> {
    let request =
        Request { out: classes, jars, dirs: &[], given: &[], report: None, zinc_api: false, timings: false };
    let opened = Universe::open_image(image);
    let mut compiled = compile(unit, (image, opened), (options, &request), &typing_classpath(&request))?;
    if compiled.later_runs || !compiled.isolated.refused.is_empty() {
        compiled.refuse_unpickled();
    }
    if !compiled.isolated.refused.is_empty() {
        let refused = compiled.isolated.refused.into_iter().map(|r| r.refusal.what);
        return Err(refused.collect::<Vec<_>>().join("\n"));
    }
    Ok((compiled.isolated.out.lowered.nir, compiled.isolated.diags))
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
        deps: (&compiled.learned.dependencies, jars),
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
