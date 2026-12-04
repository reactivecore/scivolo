//! Runs the test programs that run through their `main` from one executable: their sources
//! compiled as one unit, each in its package beside its `ProgramRun`, with a main that runs the
//! `ProgramRun`s one after another.

use crate::{check, output, program, timeout};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use testprograms::Source;

/// The programs of tests/programs run together, each with the call of its `main` in its package.
const TOGETHER: &[(&str, &str)] = &[
    ("hello", "hello()"),
    ("fib", "fib()"),
    ("nullrecv", "nullrecv()"),
    ("linktime", "linktime()"),
    ("Lw26staticvals", "Lw26staticvals()"),
];

/// Builds the executable `bin` running the wrapped `programs` through the runner; returns
/// scivolo-aot's error output if it fails.
fn build(programs: &[testprograms::Wrapped], dir: &Path, bin: &Path) -> Result<(), String> {
    let names: Vec<&str> = programs.iter().map(|w| w.source.name.as_str()).collect();
    let main = dir.join("Main.scala");
    std::fs::write(&main, testprograms::runner_main(&names)).expect("writing the runner's main");
    let mut files: Vec<PathBuf> = programs.iter().flat_map(|w| w.files.iter().cloned()).collect();
    files.extend([testprograms::runner_source(), main]);
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.args(["--main", testprograms::RUNNER_MAIN, "-o"]).arg(bin).args(&files);
    let out = output(&mut compile, "compile", timeout() * 2);
    out.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&out.stderr).into_owned())
}

/// Builds the programs of `TOGETHER` into one executable, or, when that fails, each alone, runs
/// them and compares each one's output with its `.check`.
#[test]
fn programs_run_through_their_main_from_one_executable() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-together");
    let _ = std::fs::remove_dir_all(&dir);
    let sources: Vec<Source> = TOGETHER
        .iter()
        .map(|(name, call)| Source {
            name: (*name).to_owned(),
            files: testprograms::scala_files(&program(name)),
            extra: Some(testprograms::program_run(name, call, false)),
        })
        .collect();
    let wrapped: Vec<testprograms::Wrapped> =
        sources.iter().map(|s| testprograms::wrap(s, &dir.join("src").join(&s.name))).collect();

    let mut unbuilt = BTreeMap::new();
    let mut bins = Vec::new();
    let all = dir.join("all");
    match build(&wrapped, &dir, &all) {
        Ok(()) => bins.push(all),
        Err(_) => {
            for w in &wrapped {
                let alone = dir.join(&w.source.name);
                match build(std::slice::from_ref(w), &dir, &alone) {
                    Ok(()) => bins.push(alone),
                    Err(e) => _ = unbuilt.insert(w.source.name.as_str(), format!("failed to build: {e}")),
                }
            }
        }
    }

    let mut stdout = String::new();
    let mut stderr = String::new();
    for bin in &bins {
        let run = output(&mut Command::new(bin), "run", timeout());
        stdout.push_str(&String::from_utf8_lossy(&run.stdout));
        stderr.push_str(&String::from_utf8_lossy(&run.stderr));
    }
    let ended = testprograms::read_ended(&stdout);
    let failures: Vec<String> = TOGETHER
        .iter()
        .filter_map(|(name, _)| {
            let failure = match unbuilt.get(name) {
                Some(why) => Some(why.clone()),
                None => testprograms::compare(ended.get(*name), &check(name), &stderr),
            };
            failure.map(|why| format!("{name}: {why}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
