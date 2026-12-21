//! tests/jvm/inlinedmacroerrors: the errors macros report in the code of `typeCheckErrors`, called
//! directly and through inline methods, as MUnit's `compileErrors`, are at the outermost inline
//! call (#1222), also of transparent macros and inline methods (#1269), and compiled with the
//! macros in one run (#1253). The check is dotty 3.9.0's output.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles files `names` of tests/jvm/inlinedmacroerrors into `out` with `classpath` as its class
/// path.
fn compile(out: &Path, classpath: Option<&Path>, names: &[&str]) {
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("-d").arg(out);
    if let Some(dir) = classpath {
        scivolo.arg("--cp").arg(dir);
    }
    let sources = names.iter().map(|name| root().join("tests/jvm/inlinedmacroerrors").join(name));
    let run = scivolo.args(sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Runs the program of class directories `dirs` and compares its output with the check.
fn assert_prints_the_check(dirs: &[&Path]) {
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath =
        std::env::join_paths(dirs.iter().copied().chain([library.as_path()])).expect("a class path");
    let java =
        Command::new("java").arg("-cp").arg(classpath).arg("inlinedmacroerrors").output().expect("java");
    let check =
        std::fs::read_to_string(root().join("tests/jvm/inlinedmacroerrors/use.check")).expect("the check");
    assert_eq!(String::from_utf8_lossy(&java.stdout), check, "{}", String::from_utf8_lossy(&java.stderr));
}

#[test]
fn macro_errors_in_type_check_errors_are_at_the_outermost_inline_call() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let dir = root().join("tmp/jvm-test/inlinedmacroerrors");
    let _ = std::fs::remove_dir_all(&dir);
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    compile(&lib, None, &["Macros.scala"]);
    compile(&out, Some(&lib), &["Use.scala"]);
    assert_prints_the_check(&[&out, &lib]);
}

/// Compiled in one run, the file calling the macros in the code of `typeCheckErrors` is suspended
/// until they are compiled, and prints the same, as dotty's (#1253).
#[test]
fn macro_errors_in_type_check_errors_of_the_run_are_listed() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let out = root().join("tmp/jvm-test/inlinedmacroerrors-one-run");
    let _ = std::fs::remove_dir_all(&out);
    compile(&out, None, &["Macros.scala", "Use.scala"]);
    assert_prints_the_check(&[&out]);
}
