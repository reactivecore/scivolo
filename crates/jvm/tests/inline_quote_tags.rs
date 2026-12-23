//! tests/jvm/inlinequotetags: quotes of inline methods with a `Type[T]` using parameter, inlined
//! into macro implementations, find the caller's `Type[T]` with the inline methods on the class
//! path and in the same run (#1313). The check is dotty 3.9.0's output.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn no_java() -> bool {
    let missing = Command::new("java").arg("-version").output().is_err();
    if missing {
        eprintln!("no java on the PATH: not run");
    }
    missing
}

/// Compiles files `names` of tests/jvm/inlinequotetags into `out` with `classpath` as its class path.
fn compile(out: &Path, classpath: Option<&Path>, names: &[&str]) {
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("-d").arg(out);
    if let Some(dir) = classpath {
        scivolo.arg("--cp").arg(dir);
    }
    let sources = names.iter().map(|name| root().join("tests/jvm/inlinequotetags").join(name));
    let run = scivolo.args(sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Runs the program of class directories `dirs` and compares its output with the check.
fn assert_prints_the_check(dirs: &[&Path]) {
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath =
        std::env::join_paths(dirs.iter().copied().chain([library.as_path()])).expect("a class path");
    let java = Command::new("java").arg("-cp").arg(classpath).arg("inlinequotetags").output().expect("java");
    let check =
        std::fs::read_to_string(root().join("tests/jvm/inlinequotetags/use.check")).expect("the check");
    assert_eq!(String::from_utf8_lossy(&java.stdout), check, "{}", String::from_utf8_lossy(&java.stderr));
}

#[test]
fn inlined_type_quotes_find_the_type_of_the_macro_with_the_inline_methods_on_the_class_path() {
    if no_java() {
        return;
    }
    let dir = root().join("tmp/jvm-test/inlinequotetags");
    let _ = std::fs::remove_dir_all(&dir);
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    compile(&lib, None, &["Lib.scala"]);
    compile(&out, Some(&lib), &["Macros.scala", "Use.scala"]);
    assert_prints_the_check(&[&out, &lib]);
}

#[test]
fn inlined_type_quotes_find_the_type_of_the_macro_in_one_run() {
    if no_java() {
        return;
    }
    let out = root().join("tmp/jvm-test/inlinequotetags-one-run");
    let _ = std::fs::remove_dir_all(&out);
    compile(&out, None, &["Lib.scala", "Macros.scala", "Use.scala"]);
    assert_prints_the_check(&[&out]);
}
