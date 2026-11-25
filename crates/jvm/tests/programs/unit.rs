//! Compiles the programs as units, each program's files wrapped in a package of its own.

use crate::table::Program;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Begins the package of each program, followed by its directory's name.
pub const PACKAGE_PREFIX: &str = "program_";

/// Splits the programs of one set of directives into this many units, compiled in parallel.
const UNITS: usize = 8;

/// Names the directory of the wrapped sources, one directory per program.
const SRC: &str = "src";

/// Begins the lines of `//> using` directives, which stay above the package clause.
const DIRECTIVE: &str = "//>";

/// Names the class that runs `program`'s `main` once wrapped in its package.
pub fn main_class(program: &Program) -> String {
    format!("{PACKAGE_PREFIX}{}.{}", program.dir, program.main)
}

/// Runs scivolo-jvm on `sources` into the class directory `out`, leaving out refused files.
pub fn scivolo_jvm(out: &Path, sources: &[PathBuf]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--leave-out-refused").arg("-d").arg(out).args(sources);
    command.output().expect("running scivolo-jvm")
}

/// Compiles each of `programs` from `tests` alone and unwrapped into `out`/alone/`dir`, in
/// parallel; returns why each program whose classes are missing is missing.
pub fn compile_alone<'p>(programs: &[&'p Program], tests: &Path, out: &Path) -> BTreeMap<&'p str, String> {
    std::thread::scope(|s| {
        let runs: Vec<_> = programs
            .iter()
            .map(|p| s.spawn(|| (p.dir, scivolo_jvm(&alone_dir(out, p), &scala_files(&tests.join(p.dir))))))
            .collect();
        let runs = runs.into_iter().map(|r| r.join().expect("a compiling thread"));
        runs.filter(|(_, run)| !run.status.success())
            .map(|(dir, run)| (dir, format!("failed to compile: {}", String::from_utf8_lossy(&run.stderr))))
            .collect()
    })
}

/// Names the class directory of `program` compiled alone into `out`.
pub fn alone_dir(out: &Path, program: &Program) -> PathBuf {
    out.join("alone").join(program.dir)
}

/// Compiles `programs` from `tests` into `out`: the programs of each set of `//> using`
/// directives split in table order into `UNITS` units, the units in parallel; returns why each
/// program whose classes are missing is missing. When a unit fails other than by refusing files,
/// its programs are compiled one by one.
pub fn compile<'p>(programs: &[&'p Program], tests: &Path, out: &Path) -> BTreeMap<&'p str, String> {
    let src = out.join(SRC);
    let mut by_directives: BTreeMap<String, Vec<Wrapped<'p>>> = BTreeMap::new();
    for program in programs {
        let wrapped = wrap(program, &tests.join(program.dir), &src.join(program.dir));
        by_directives.entry(wrapped.directives.clone()).or_default().push(wrapped);
    }

    let classes = out.join("classes");
    let units = by_directives.values().flat_map(|w| w.chunks(w.len().div_ceil(UNITS)));
    std::thread::scope(|s| {
        let runs: Vec<_> = units.map(|unit| s.spawn(|| compile_unit(unit, &classes))).collect();
        runs.into_iter().flat_map(|r| r.join().expect("a compiling thread")).collect()
    })
}

/// A program's files wrapped in its package: its `//> using` directives and the wrapped files.
struct Wrapped<'p> {
    program: &'p Program,
    directives: String,
    files: Vec<PathBuf>,
}

/// Writes the `.scala` files of `dir` into `src`, each with the package clause of `program` at
/// the start of its first line that is no directive, so that the lines keep their numbers.
fn wrap<'p>(program: &'p Program, dir: &Path, src: &Path) -> Wrapped<'p> {
    std::fs::create_dir_all(src).expect("creating the wrapped sources' directory");
    let mut directives = Vec::new();
    let mut files = Vec::new();
    for path in scala_files(dir) {
        let text = std::fs::read_to_string(&path).expect("a source file");
        let head: Vec<&str> = text.lines().take_while(|l| l.starts_with(DIRECTIVE)).collect();
        let at = head.iter().map(|l| l.len() + 1).sum::<usize>().min(text.len());
        directives.extend(head.into_iter().map(str::to_owned));
        let wrapped = format!("{}package {PACKAGE_PREFIX}{}; {}", &text[..at], program.dir, &text[at..]);
        let target = src.join(path.file_name().expect("a file name"));
        std::fs::write(&target, wrapped).expect("writing a wrapped source");
        files.push(target);
    }
    directives.sort();
    directives.dedup();
    Wrapped { program, directives: directives.join("\n"), files }
}

/// Lists the `.scala` files of `dir`, sorted.
pub fn scala_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {dir:?}: {e}"));
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    files.sort();
    files
}

/// Compiles `unit` into `classes`; returns why each program whose classes are missing is missing.
fn compile_unit<'p>(unit: &[Wrapped<'p>], classes: &Path) -> Vec<(&'p str, String)> {
    let sources: Vec<PathBuf> = unit.iter().flat_map(|w| w.files.iter().cloned()).collect();
    let run = scivolo_jvm(classes, &sources);
    if run.status.success() {
        return Vec::new();
    }

    let stderr = String::from_utf8_lossy(&run.stderr);
    let refused: Vec<(&'p str, String)> = unit
        .iter()
        .filter_map(|w| {
            let dir = format!("{SRC}/{}/", w.program.dir);
            let of_program = |l: &&str| l.split_once(": ").is_some_and(|(file, _)| file.contains(&dir));
            let lines: Vec<&str> = stderr.lines().filter(of_program).collect();
            (!lines.is_empty()).then(|| (w.program.dir, format!("refused: {}", lines.join("\n"))))
        })
        .collect();
    if !refused.is_empty() {
        return refused;
    }

    unit.iter()
        .filter_map(|w| {
            let run = scivolo_jvm(classes, &w.files);
            let failed = format!("failed to compile: {}", String::from_utf8_lossy(&run.stderr));
            (!run.status.success()).then_some((w.program.dir, failed))
        })
        .collect()
}
