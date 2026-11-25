//! Compiles the programs: as units through `testprograms`, or each alone.

use crate::table::Program;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Runs scivolo-jvm on `sources` into the class directory `out`, leaving out refused files.
pub fn scivolo_jvm(out: &Path, sources: &[PathBuf]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--leave-out-refused").arg("-d").arg(out).args(sources);
    command.output().expect("running scivolo-jvm")
}

/// Compiles each of `programs` from `tests` alone and unwrapped into `out`/alone/`dir`, in
/// parallel; returns why each program whose classes are missing is missing.
pub fn compile_alone(programs: &[&Program], tests: &Path, out: &Path) -> BTreeMap<String, String> {
    std::thread::scope(|s| {
        let runs: Vec<_> = programs
            .iter()
            .map(|p| {
                let sources = testprograms::scala_files(&tests.join(p.dir));
                s.spawn(move || (p.dir, scivolo_jvm(&alone_dir(out, p), &sources)))
            })
            .collect();
        let runs = runs.into_iter().map(|r| r.join().expect("a compiling thread"));
        runs.filter(|(_, run)| !run.status.success())
            .map(|(dir, run)| {
                (dir.to_owned(), format!("failed to compile: {}", String::from_utf8_lossy(&run.stderr)))
            })
            .collect()
    })
}

/// Names the class directory of `program` compiled alone into `out`.
pub fn alone_dir(out: &Path, program: &Program) -> PathBuf {
    out.join("alone").join(program.dir)
}
