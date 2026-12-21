//! tests/jvm/repeatedmacro: macros that splice a repeated parameter `xs: T*`, quoted as an
//! `Expr[Seq[T]]`, where a `Seq[T]`, an `Iterable[T]` or repeated arguments are expected. The check
//! is dotty 3.9.0's output.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles the file `name` of tests/jvm/repeatedmacro, or all of them for none, into `out` with
/// `classpath` as its class path.
fn compile(out: &Path, classpath: Option<&Path>, name: Option<&str>) {
    let sources = root().join("tests/jvm/repeatedmacro");
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("-d").arg(out);
    if let Some(dir) = classpath {
        scivolo.arg("--cp").arg(dir);
    }
    let names = name.map_or(vec!["Mac.scala", "Use.scala"], |n| vec![n]);
    let run = scivolo.args(names.iter().map(|n| sources.join(n))).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Runs `rm.Use` of `dirs` on java, if there is one, and compares its output with the check.
fn prints_the_check(dirs: &[&Path]) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath =
        std::env::join_paths(dirs.iter().copied().chain([library.as_path()])).expect("a class path");
    let java = Command::new("java").arg("-Xverify:all").arg("-cp").arg(classpath).arg("rm.Use").output();
    let java = java.expect("java");
    let check = std::fs::read_to_string(root().join("tests/jvm/repeatedmacro/use.check")).expect("the check");
    assert_eq!(String::from_utf8_lossy(&java.stdout), check, "{}", String::from_utf8_lossy(&java.stderr));
}

/// Makes an empty directory `name` under tmp/jvm-test.
fn test_dir(name: &str) -> PathBuf {
    let dir = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    dir
}

#[test]
fn a_repeated_parameter_is_spliced_as_a_sequence_by_a_macro_of_the_same_run() {
    let out = test_dir("repeatedmacro-same-run").join("out");
    compile(&out, None, None);
    prints_the_check(&[&out]);
}

#[test]
fn a_repeated_parameter_is_spliced_as_a_sequence_by_a_macro_read_from_tasty() {
    let dir = test_dir("repeatedmacro-library");
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    compile(&lib, None, Some("Mac.scala"));
    compile(&out, Some(&lib), Some("Use.scala"));
    prints_the_check(&[&out, &lib]);
}
