//! scivolo-js's errors on programs dotty -scalajs rejects in its typer, with dotty's messages.

use std::path::Path;
use std::process::Command;

/// Compiles `program` as `name` with scivolo-js and asserts that it fails with `message`.
fn rejects(name: &str, program: &str, message: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test/neg-messages").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    std::fs::write(dir.join("A.scala"), program).expect("a source file");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(&dir)
        .args(["-d", "out", "A.scala"])
        .output()
        .expect("running scivolo-js");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains(message), "{stderr}");
}

/// The implicits of `js.|` are no candidates of dotty's import suggestions, so a value that
/// does not conform is a type mismatch (dotty's tests/neg-scalajs/type-mismatch.scala).
#[test]
fn a_mismatch_under_the_js_import_is_reported() {
    let program =
        "import scala.scalajs.js._\nobject A { def f = { val msg = \"hello\"; val n: Int = msg } }\n";
    rejects("mismatch", program, "A.scala:2:53: Found:    (msg : String)\nRequired: Int");
}

/// `ConstructorTag.materialize[T <: js.Any]` is the one candidate for `ConstructorTag[C]` and
/// does not match it (dotty's tests/neg-scalajs/jsconstructortag-error-in-typer.scala).
#[test]
fn a_candidate_outside_its_bounds_is_reported_as_not_matching() {
    let program = "import scala.scalajs.js\nclass C\nobject A { val a = js.constructorTag[C] }\n";
    let message = "A.scala:3:39: No given instance of type scala.scalajs.js.ConstructorTag[C] was found for \
        parameter tag of method constructorTag in package scala.scalajs.js.\nI found:\n   \
        scala.scalajs.js.ConstructorTag.materialize[T]\n\nBut method materialize in object ConstructorTag \
        does not match type scala.scalajs.js.ConstructorTag[C].";
    rejects("constructor-tag", program, message);
}
