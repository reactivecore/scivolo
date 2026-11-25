//! The programs of tests/jvm compiled as units and run from one JVM, each against its `.check`.

mod run;
mod table;
mod unit;

use std::path::{Path, PathBuf};
use std::process::Command;
use table::{ALONE, PROGRAMS, Program};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn programs_run_on_the_jvm() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let out = root().join("tmp/jvm-test/programs");
    let _ = std::fs::remove_dir_all(&out);
    let runner = out.join("runner");
    let compiled = unit::scivolo_jvm(
        &runner,
        &[Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/Runner.scala")],
    );
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let tests = root().join("tests/jvm");
    let (alone, wrapped): (Vec<&Program>, Vec<&Program>) =
        PROGRAMS.iter().partition(|p| ALONE.contains(&p.dir));
    let mut missing = unit::compile(&wrapped, &tests, &out);
    missing.extend(unit::compile_alone(&alone, &tests, &out));

    let arg = |p: &Program| match ALONE.contains(&p.dir) {
        true => format!("{}={}", p.main, unit::alone_dir(&out, p).display()),
        false => unit::main_class(p),
    };
    let args: Vec<String> = PROGRAMS.iter().filter(|p| !missing.contains_key(p.dir)).map(arg).collect();
    let classpath = [runner, out.join("classes"), root().join("ref/libs/scala-library-3.9.0.jar")];
    let (ended, stderr) = run::run(&classpath, &args);

    let failures: Vec<String> = PROGRAMS
        .iter()
        .filter_map(|p| {
            let failure = match missing.get(p.dir) {
                Some(why) => Some(why.clone()),
                None => check(p, ended.get(&arg(p)), &stderr),
            };
            failure.map(|why| format!("{} ({}): {why}", p.dir, p.what))
        })
        .collect();
    let report = failures.join("\n\n");
    assert!(failures.is_empty(), "{} of {} programs failed:\n\n{report}", failures.len(), PROGRAMS.len());
}

/// Compares how `program` ended with its `.check`; returns why it fails, if it does.
fn check(program: &Program, ended: Option<&run::Ended>, stderr: &str) -> Option<String> {
    let Some(ended) = ended else {
        return Some(format!("did not run; the JVM's standard error:\n{stderr}"));
    };
    if ended.status != "ok" {
        return Some(format!("threw {} after printing:\n{}", ended.status, ended.output));
    }
    let dir = root().join("tests/jvm").join(program.dir);
    let expected =
        std::fs::read_to_string(dir.join(format!("{}.check", program.dir))).expect("a .check file");
    (ended.output != expected).then(|| format!("printed\n{}\ninstead of\n{expected}", ended.output))
}
