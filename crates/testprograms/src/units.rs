use crate::wrap::{Source, Wrapped, wrap};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

/// Splits the programs of one set of directives into this many units, compiled in parallel.
const UNITS: usize = 8;

/// Names the directory of the wrapped sources under the output, one directory per program.
const SRC: &str = "src";

/// Names the directory of the compiled units under the output.
const CLASSES: &str = "classes";

/// Runs a backend's compiler on Scala files into an output directory, writing the files of the
/// programs it accepts though it refuses others (`--leave-out-refused`).
pub type Compile<'c> = &'c (dyn Fn(&Path, &[PathBuf]) -> Output + Sync);

/// Compiles `sources`, each wrapped in its package under `out`/src, into `out`/classes: the
/// programs of each set of `//> using` directives split in table order into `UNITS` units, the
/// units in parallel. Returns the output directory and why each program whose files are missing
/// is missing, by name: the refusals of its files, or, when a unit fails other than by refusing
/// files and its programs are compiled one by one, its own failure.
pub fn compile_units(
    sources: &[Source],
    out: &Path,
    compile: Compile,
) -> (PathBuf, BTreeMap<String, String>) {
    let mut by_directives: BTreeMap<String, Vec<Wrapped>> = BTreeMap::new();
    for source in sources {
        let wrapped = wrap(source, &out.join(SRC).join(&source.name));
        by_directives.entry(wrapped.directives.clone()).or_default().push(wrapped);
    }

    let classes = out.join(CLASSES);
    let units = by_directives.values().flat_map(|w| w.chunks(w.len().div_ceil(UNITS)));
    let missing = std::thread::scope(|s| {
        let runs: Vec<_> = units.map(|unit| s.spawn(|| compile_unit(unit, &classes, compile))).collect();
        runs.into_iter().flat_map(|r| r.join().expect("a compiling thread")).collect()
    });
    (classes, missing)
}

/// Compiles `unit` into `classes`; returns why each program whose files are missing is missing.
fn compile_unit(unit: &[Wrapped], classes: &Path, compile: Compile) -> Vec<(String, String)> {
    let files: Vec<PathBuf> = unit.iter().flat_map(|w| w.files.iter().cloned()).collect();
    let run = compile(classes, &files);
    if run.status.success() {
        return Vec::new();
    }

    let stderr = String::from_utf8_lossy(&run.stderr);
    let refused: Vec<(String, String)> = unit
        .iter()
        .filter_map(|w| {
            let dir = format!("{SRC}/{}/", w.source.name);
            let of_program = |l: &&str| l.split_once(": ").is_some_and(|(file, _)| file.contains(&dir));
            let lines: Vec<&str> = stderr.lines().filter(of_program).collect();
            (!lines.is_empty()).then(|| (w.source.name.clone(), format!("refused: {}", lines.join("\n"))))
        })
        .collect();
    if !refused.is_empty() {
        return refused;
    }

    let alone = unit.iter().map(|w| (w, compile(classes, &w.files)));
    alone
        .filter(|(_, run)| !run.status.success())
        .map(|(w, run)| {
            let failure = format!("failed to compile: {}", String::from_utf8_lossy(&run.stderr));
            (w.source.name.clone(), failure)
        })
        .collect()
}
