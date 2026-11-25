//! The programs of tests/jvm compiled as units and run from one JVM, each against its `.check`.

mod run;
mod table;
mod unit;

use std::path::{Path, PathBuf};
use std::process::Command;
use table::{ALONE, PROGRAMS, Program};
use testprograms::Source;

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
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/JvmRunner.scala");
    let compiled = unit::scivolo_jvm(&runner, &[source, testprograms::runner_source()]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let tests = root().join("tests/jvm");
    let (alone, wrapped): (Vec<&Program>, Vec<&Program>) =
        PROGRAMS.iter().partition(|p| ALONE.contains(&p.dir));
    let sources: Vec<Source> = wrapped
        .iter()
        .map(|p| Source {
            name: p.dir.to_owned(),
            files: testprograms::scala_files(&tests.join(p.dir)),
            extra: None,
        })
        .collect();
    let (classes, mut missing) = testprograms::compile_units(&sources, &out, &unit::scivolo_jvm);
    missing.extend(unit::compile_alone(&alone, &tests, &out));

    let arg = |p: &Program| match ALONE.contains(&p.dir) {
        true => format!("{}={}", p.main, unit::alone_dir(&out, p).display()),
        false => format!("{}.{}", testprograms::package(p.dir), p.main),
    };
    let args: Vec<String> = PROGRAMS.iter().filter(|p| !missing.contains_key(p.dir)).map(arg).collect();
    let classpath = [runner, classes, root().join("ref/libs/scala-library-3.9.0.jar")];
    let (ended, stderr) = run::run(&classpath, &args);

    let failures: Vec<String> = PROGRAMS
        .iter()
        .filter_map(|p| {
            let failure = match missing.get(p.dir) {
                Some(why) => Some(why.clone()),
                None => {
                    let check = tests.join(p.dir).join(format!("{}.check", p.dir));
                    let expected = std::fs::read_to_string(check).expect("a .check file");
                    testprograms::compare(ended.get(&arg(p)), &expected, &stderr)
                }
            };
            failure.map(|why| format!("{} ({}): {why}", p.dir, p.what))
        })
        .collect();
    let report = failures.join("\n\n");
    assert!(failures.is_empty(), "{} of {} programs failed:\n\n{report}", failures.len(), PROGRAMS.len());
}
