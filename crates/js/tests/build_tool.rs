//! What scivolo-js gives a build tool: the report of a run, the Java sources' declarations, and the
//! class path of Scala.js, without Scala Native's libraries.

use std::path::{Path, PathBuf};
use std::process::Output;

/// A program with a main class.
const HELLO: &str =
    "package hello\n\nobject Main {\n  def main(args: Array[String]): Unit = println(\"hi\")\n}\n";

/// A program dotty -scalajs rejects with E008 at `scalanative` (offset 13): Scala Native is not on
/// its class path.
const NATIVE: &str = "import scala.scalanative.unsafe.CInt\n\nobject N {\n  val i: CInt = 1\n}\n";

/// A Java source declaring `hello.J`.
const JAVA: &str = "package hello;\n\npublic class J {\n  public static int answer() { return 42; }\n}\n";

/// A program calling the Java source's method.
const USES_JAVA: &str =
    "package hello\n\nobject Main {\n  def main(args: Array[String]): Unit = println(J.answer())\n}\n";

/// A program declaring `hello.J` too.
const CLASHES_WITH_JAVA: &str = "package hello\n\nclass J\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `sources` (file name, text) in `tmp/js-test/build-tool/<name>` with scivolo-js and
/// `args`, writing the report; gives the run and the report.
fn compile(name: &str, sources: &[(&str, &str)], args: &[&str]) -> (Output, String) {
    let dir = root().join("tmp/js-test/build-tool").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for (file, text) in sources {
        std::fs::write(dir.join(file), text).expect("a source file");
    }
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(&dir).args(args).args(["--report", "report.tsv", "-d", "out"]);
    let run = command.args(sources.iter().map(|(file, _)| file)).output().expect("running scivolo-js");
    let report = std::fs::read_to_string(dir.join("report.tsv")).unwrap_or_default();
    (run, report)
}

#[test]
fn the_report_names_the_classes_their_api_and_the_main_class() {
    let (run, report) = compile("report", &[("Main.scala", HELLO)], &["--zinc-api"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let lines: Vec<&str> = report.lines().collect();
    assert!(lines.contains(&"class\thello/Main.class\tMain.scala\thello.Main\thello.Main"), "{report}");
    assert!(lines.contains(&"main\thello.Main\tMain.scala"), "{report}");
    assert!(lines.iter().any(|l| l.starts_with("api\tMain.scala\thello.Main\tobject\t")), "{report}");
    assert!(root().join("tmp/js-test/build-tool/report/out/hello/Main.sjsir").exists());
}

#[test]
fn java_sources_are_read_for_their_declarations_only() {
    let (run, _) = compile("java", &[("J.java", JAVA), ("Main.scala", USES_JAVA)], &[]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let out = root().join("tmp/js-test/build-tool/java/out/hello");
    assert!(out.join("Main.sjsir").exists());
    assert!(!out.join("J.sjsir").exists() && !out.join("J.class").exists());

    let (run, _) = compile("java-clash", &[("J.java", JAVA), ("Main.scala", CLASHES_WITH_JAVA)], &[]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("hello.J is already defined as a class of the Java sources"), "{stderr}");
}

#[test]
fn scala_native_is_not_on_the_class_path() {
    let (run, report) = compile("native", &[("Main.scala", NATIVE)], &[]);
    assert!(!run.status.success());
    let problem = "problem\terror\tMain.scala\t1\t13\t13\timport scala.scalanative.unsafe.CInt\tE008\t\
                   value scalanative is not a member of scala";
    assert!(report.lines().any(|l| l == problem), "{report}");
}
