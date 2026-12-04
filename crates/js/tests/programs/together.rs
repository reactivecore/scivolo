//! Runs the programs that need no run of their own from one node process: compiled as units, each
//! in its package beside its `ProgramRun`, and linked into one module that runs the `ProgramRun`s
//! one after another.

use crate::{Linker, NO_MODULE, check_file, output_within, root, sources};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;
use testprograms::Source;

/// The longest the compile, link or run of all programs together may take.
const TOGETHER_TIMEOUT: Duration = Duration::from_secs(300);

/// Runs scivolo-js from the repository root on `files` into `out`, seeing the runner's TASTy in
/// `runner`, if given, and leaving out refused files.
fn scivolo_js(runner: Option<&Path>, out: &Path, files: &[PathBuf]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    cmd.current_dir(root()).arg("--leave-out-refused");
    if let Some(runner) = runner {
        cmd.arg("--cp").arg(runner);
    }
    cmd.arg("-d").arg(out).args(files);
    output_within(&mut cmd, "scivolo-js", TOGETHER_TIMEOUT).unwrap_or_else(|e| panic!("{e}"))
}

/// Compiles, links and runs the programs `mains` names, each with the class of its `main`, under
/// node, linking again without the programs a failed link names; describes how each fails,
/// prefixed by its name.
pub fn run_together(linker: &Linker, mains: &[(String, String)]) -> Vec<String> {
    let out = root().join("tmp/js-test/together");
    let _ = std::fs::remove_dir_all(&out);
    let runner = out.join("runner");
    let compiled = scivolo_js(None, &runner, &[testprograms::runner_source()]);
    if !compiled.status.success() {
        return vec![format!("the runner: {}", String::from_utf8_lossy(&compiled.stderr))];
    }

    let sources: Vec<Source> = mains
        .iter()
        .map(|(name, main)| Source {
            name: name.clone(),
            files: sources(name).iter().map(|f| root().join(f)).collect(),
            extra: Some(testprograms::program_run(name, &format!("{main}.main(Array())"), true)),
        })
        .collect();
    let (classes, mut missing) =
        testprograms::compile_units(&sources, &out, &|dir, files| scivolo_js(Some(&runner), dir, files));
    let mut ran: Vec<&str> =
        mains.iter().map(|(n, _)| n.as_str()).filter(|n| !missing.contains_key(*n)).collect();

    let dirs = [runner, classes];
    let (stdout, stderr) = loop {
        let e = match link_and_run(linker, &out, &dirs, &ran) {
            Ok(run) => break run,
            Err(e) => e,
        };
        let named = |n: &&str| e.contains(&format!("{}.", testprograms::package(n)));
        let (failed, rest): (Vec<&str>, Vec<&str>) = ran.into_iter().partition(named);
        if failed.is_empty() {
            return vec![format!("the programs together: {e}")];
        }
        missing.extend(failed.into_iter().map(|n| (n.to_owned(), e.clone())));
        ran = rest;
    };
    let ended = testprograms::read_ended(&stdout);
    let failures = mains.iter().filter_map(|(name, _)| {
        let failure = match missing.get(name) {
            Some(why) => Some(why.clone()),
            None => {
                let expected = std::fs::read_to_string(check_file(name)).unwrap_or_default();
                testprograms::compare(ended.get(name), &expected, &stderr)
            }
        };
        failure.map(|why| format!("{name}: {why}"))
    });
    failures.collect()
}

/// Links the IR in `dirs` with `linker` into `out`/js, its main methods the `ProgramRun`s of the
/// programs `names`, and runs it under node; returns its standard output and error.
fn link_and_run(
    linker: &Linker,
    out: &Path,
    dirs: &[PathBuf],
    names: &[&str],
) -> Result<(String, String), String> {
    let js = out.join("js");
    std::fs::create_dir_all(&js).expect("the output directory");
    let mut link = Command::new(&linker.ld);
    link.args(["-q", "-c", "--noStdlib", "-n", "-z"]).arg(&js).args(["-k", NO_MODULE]);
    for name in names {
        link.args(["-mm", &testprograms::program_run_main(name)]);
    }
    let link = output_within(link.args(dirs).args(&linker.libs), "scala-js-ld", TOGETHER_TIMEOUT)?;
    if !link.status.success() {
        return Err(format!("linking failed: {}", String::from_utf8_lossy(&link.stderr)));
    }
    let run = output_within(Command::new("node").arg(js.join("main.js")), "node", TOGETHER_TIMEOUT)?;
    Ok((String::from_utf8_lossy(&run.stdout).into_owned(), String::from_utf8_lossy(&run.stderr).into_owned()))
}
