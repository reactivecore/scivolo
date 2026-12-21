//! Inline methods of a library compiled before with `scivolo-aot -d`, inlined into an executable.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs scivolo-aot in `dir` with `args`.
fn aot(dir: &Path, args: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    run.current_dir(dir).args(args).output().expect("running scivolo-aot")
}

fn assert_success(run: &Output) {
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// A class mixing in a local trait of an inline method of a library implements the super accessor
/// the trait's TASTy declares (#1264).
#[test]
fn inlined_local_traits_get_their_super_accessors_implemented() {
    prints_its_check("inlinedtraitsuper");
}

/// Copies of local traits and abstract classes of an inline method of a library keep their
/// abstract methods, which lambdas implement (#1264).
#[test]
fn lambdas_implement_inlined_local_traits() {
    prints_its_check("inlinedlambdas");
}

/// Compiles tests/jvm/`name`/lib/lib.scala, then tests/jvm/`name`/`name`.scala against it, links
/// main class `name` and compares the executable's output with `name`.check.
fn prints_its_check(name: &str) {
    let src = root().join("tests/jvm").join(name);
    let dir = root().join("tmp/aot-test/library-inlines").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let (lib, main) = (src.join("lib/lib.scala"), src.join(format!("{name}.scala")));
    assert_success(&aot(&dir, &["-d", "lib", lib.to_str().expect("a path")]));
    assert_success(&aot(&dir, &["--cp", "lib", "-d", "out", main.to_str().expect("a path")]));
    assert_success(&aot(&dir, &["--cp", "lib", "--cp", "out", "--main", name, "-o", "main.bin"]));

    let run = Command::new(dir.join("main.bin")).output().expect("running the executable");
    assert_success(&run);
    let check = std::fs::read_to_string(src.join(format!("{name}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
