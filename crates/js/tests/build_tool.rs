//! What scivolo-js gives a build tool: the report of a run, the refusal of an older linker, and the
//! class path of Scala.js, without Scala Native's libraries.

use std::path::{Path, PathBuf};
use std::process::Output;

/// A program with a main class.
const HELLO: &str =
    "package hello\n\nobject Main {\n  def main(args: Array[String]): Unit = println(\"hi\")\n}\n";

/// A program dotty -scalajs rejects with E008 at `scalanative` (offset 13): Scala Native is not on
/// its class path.
const NATIVE: &str = "import scala.scalanative.unsafe.CInt\n\nobject N {\n  val i: CInt = 1\n}\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `source` as `Main.scala` in `tmp/js-test/build-tool/<name>` with scivolo-js and
/// `args`, writing the report; gives the run and the report.
fn compile(name: &str, source: &str, args: &[&str]) -> (Output, String) {
    let dir = root().join("tmp/js-test/build-tool").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    std::fs::write(dir.join("Main.scala"), source).expect("a source file");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(&dir).args(args).args(["--report", "report.tsv", "-d", "out", "Main.scala"]);
    let run = command.output().expect("running scivolo-js");
    let report = std::fs::read_to_string(dir.join("report.tsv")).unwrap_or_default();
    (run, report)
}

#[test]
fn the_report_names_the_classes_their_api_and_the_main_class() {
    let (run, report) = compile("report", HELLO, &["--zinc-api"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let lines: Vec<&str> = report.lines().collect();
    assert!(lines.contains(&"class\thello/Main.class\tMain.scala\thello.Main\thello.Main"), "{report}");
    assert!(lines.contains(&"main\thello.Main\tMain.scala"), "{report}");
    assert!(lines.iter().any(|l| l.starts_with("api\tMain.scala\thello.Main\tobject\t")), "{report}");
    assert!(root().join("tmp/js-test/build-tool/report/out/hello/Main.sjsir").exists());
}

#[test]
fn a_linker_older_than_the_ir_is_refused() {
    let (run, _) = compile("old-linker", HELLO, &["--scalajs-version", "1.21.0"]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("Scala.js 1.21.0 cannot link the Scala.js IR 1.22"), "{stderr}");
    let (run, _) = compile("new-linker", HELLO, &["--scalajs-version", "1.22.0"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

#[test]
fn scala_native_is_not_on_the_class_path() {
    let (run, report) = compile("native", NATIVE, &[]);
    assert!(!run.status.success());
    let problem = "problem\terror\tMain.scala\t1\t13\t13\timport scala.scalanative.unsafe.CInt\tE008\t\
                   value scalanative is not a member of scala";
    assert!(report.lines().any(|l| l == problem), "{report}");
}
