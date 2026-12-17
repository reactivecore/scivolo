//! Links `tests/aot/exports/exports.c`, which calls the functions `exports.scala` exports.

use crate::{build_with, run_bin, timeout};
use std::path::Path;
use std::process::Command;

/// `@exported` and `@exportAccessors` functions are called by their C names from Scala, from C
/// and from a thread C created; one loads its object. The output is Scala Native's with
/// `twice(21)` for `c.again(21)`, which it does not link (`docs/upstream-bugs.md`, 87).
#[test]
fn exported_functions_are_called_by_their_c_names() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/exports");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-exports");
    std::fs::create_dir_all(&dir).expect("the test's directory");
    let object = dir.join("exports.o");
    build_with(Command::new("cc").arg("-c").arg(sources.join("exports.c")), &object, timeout());

    let bin = dir.join("exports");
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.arg("--native-linking").arg(&object).args(["--main", "exports"]).arg(&sources);
    build_with(&mut compile, &bin, timeout());
    let expected = std::fs::read_to_string(sources.join("exports.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}
