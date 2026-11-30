//! scivolo-js's error on a type argument outside the bound of a Scala.js library method: the
//! bound shown by its full name, as dotty shows a type of a Scala 2 library.

use std::path::Path;
use std::process::Command;

/// A program dotty -scalajs rejects with E057 on line 2.
const PROGRAM: &str = "class ScalaClass\nobject A { val a = scala.scalajs.js.constructorOf[ScalaClass] }\n";
/// dotty's message on `PROGRAM`.
const MESSAGE: &str =
    "B.scala:2:50: Type argument ScalaClass does not conform to upper bound scala.scalajs.js.Any";

#[test]
fn bounds_of_scala2_library_types_show_their_full_names() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test/bound-messages");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    std::fs::write(dir.join("B.scala"), PROGRAM).expect("a source file");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(&dir)
        .args(["-d", "out", "B.scala"])
        .output()
        .expect("running scivolo-js");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains(MESSAGE), "{stderr}");
}
