//! scivolo-js's exit status, output and error output on a program with a warning, under the
//! options that make warnings fatal or not.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A program dotty -scalajs warns of once, on line 2.
const WARNED: &str = "object Color extends Enumeration {\n  val c = { println(); Value }\n}\n";
/// The beginning of the warning on `WARNED`.
const WARNING: &str = "warning: W.scala:2:23: Could not transform call to scala.Enumeration.Value.";
/// Lines after `WARNED` that dotty -scalajs reports an error of the warning's phase on, on line 5.
const BROKEN: &str = "object Broken extends scala.scalajs.js.Object {\n  \
                      @scala.scalajs.js.annotation.JSName(Color.toString) def f: Int = 1\n}\n";
/// The error on `BROKEN`.
const BROKEN_ERROR: &str = "W.scala:5:38: A String argument to JSName must be a literal string";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `WARNED` in `tmp/js-test/warnings/<name>` with scivolo-js under `options`; tells
/// whether it wrote IR.
fn compile(name: &str, options: &[&str]) -> (Output, bool) {
    let (run, dir) = compile_files(name, options, &[("W.scala", WARNED)]);
    (run, dir.join("out/Color$.sjsir").exists())
}

/// Compiles `files` (name, text) in `tmp/js-test/warnings/<name>` with scivolo-js under
/// `options`; returns the run and the directory.
fn compile_files(name: &str, options: &[&str], files: &[(&str, &str)]) -> (Output, PathBuf) {
    let dir = root().join("tmp/js-test/warnings").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for (file, text) in files {
        std::fs::write(dir.join(file), text).expect("a source file");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(&dir).args(options.iter().map(|o| format!("--scalac-option={o}")));
    command.args(["-d", "out"]).args(files.iter().map(|(file, _)| file));
    (command.output().expect("running scivolo-js"), dir)
}

#[test]
fn warnings_of_files_with_errors_are_printed_beside_the_errors() {
    let broken = format!("{WARNED}{BROKEN}");
    let (run, _) = compile_files("with-errors", &[], &[("W.scala", &broken)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.starts_with(WARNING), "{stderr}");
    assert!(stderr.contains(BROKEN_ERROR), "{stderr}");

    let other = WARNED.replace("Color", "Other");
    let files = [("W.scala", broken.as_str()), ("Other.scala", other.as_str())];
    let (run, _) = compile_files("with-errors-and-others", &[], &files);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains(WARNING) && stderr.contains(BROKEN_ERROR), "{stderr}");
    assert!(stderr.contains("warning: Other.scala:2:23: Could not transform"), "{stderr}");
}

/// A class dotty's parser warns of on lines 4 and 5.
const PARSER_WARNED: &str = "trait A\ntrait B\nclass C {\n  private[this] val a: Int = 1\n  \
                             def f(x: A with B): Int = a\n}\n";

/// The error of a phase stays where a check of a later phase reports at a position it encloses,
/// of which dotty's reporter shows the first (#1341).
#[test]
fn an_error_of_a_phase_hides_the_check_of_a_later_one() {
    let native = "import scala.scalajs.js\nimport scala.scalajs.js.annotation.JSGlobal\n\
                  class A\nclass B\n@js.native\n@JSGlobal(\"O\")\nobject O extends js.Object {\n  \
                  def m(x: A): Int = x match { case _: B => 1; case _ => 2 }\n}\n";
    let (run, _) = compile_files("native-member", &[], &[("N.scala", native)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let only = "type errors: N.scala:8:23: Concrete members of JS native types may only call js.native.";
    assert_eq!(stderr.lines().collect::<Vec<&str>>(), [only], "{stderr}");
}

/// dotty runs no phase after an error of `PrepJSInterop`, so the pattern matcher and erasure
/// report nothing (#1340).
#[test]
fn an_error_of_a_phase_leaves_out_the_messages_of_later_ones() {
    let native = "import scala.scalajs.js\nimport scala.scalajs.js.annotation.JSGlobal\n\
                  class A\nclass B\n@js.native\n@JSGlobal(\"O\")\nobject O extends js.Object {\n  \
                  def m(x: A): Int = 1\n}\nobject Q {\n  \
                  def h(x: A) = x match { case _: B => 1; case _ => 2 }\n  \
                  def e(x: Option[Int]) = x match { case Some(_) => 1 }\n}\n";
    let (run, _) = compile_files("native-beside", &[], &[("N.scala", native)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let only = "type errors: N.scala:8:21: Concrete members of JS native types may only call js.native.";
    assert_eq!(stderr.lines().collect::<Vec<&str>>(), [only], "{stderr}");
}

#[test]
fn parser_warnings_are_printed_also_beside_type_errors() {
    let first = "warning: P.scala:4:9: Ignoring [this] qualifier.";
    let second = "warning: P.scala:5:13: with as a type operator has been deprecated; use & instead";
    let (run, _) = compile_files("parser", &[], &[("P.scala", PARSER_WARNED)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success() && stderr.starts_with(first), "{stderr}");
    assert!(stderr.find(first) < stderr.find(second), "{stderr}");

    let broken = format!("{PARSER_WARNED}object D {{ val b: String = 1 }}\n");
    let (run, _) = compile_files("parser-with-errors", &[], &[("P.scala", &broken)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.starts_with(first) && stderr.contains(second), "{stderr}");
    assert!(stderr.contains("P.scala:7:27: Found:    (1 : Int)"), "{stderr}");
}

#[test]
fn warnings_fail_a_run_only_under_werror_or_a_wconf_error_rule() {
    let cases: [(&str, &[&str], bool, &str); 4] = [
        ("plain", &[], true, ""),
        ("werror", &["-Werror"], false, lower::WERROR),
        ("wconf-error", &["-Wconf:msg=Enumeration:e"], false, lower::WCONF_ERROR),
        ("wconf-other", &["-Werror", "-Wconf:cat=deprecation:s"], false, lower::WERROR),
    ];
    for (name, options, success, last) in cases {
        let (run, wrote) = compile(name, options);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!((run.status.success(), wrote), (success, success), "{name}: {stderr}");
        let warned = stderr.lines().next().is_some_and(|l| l.ends_with(&WARNING["warning: ".len()..]));
        assert!(warned && stderr.trim_end().ends_with(last), "{name}: {stderr}");
    }
    for (name, options) in
        [("nowarn", &["-Werror", "-nowarn"]), ("wconf-silent", &["-Werror", "-Wconf:any:s"])]
    {
        let (run, wrote) = compile(name, options);
        assert!(run.status.success() && wrote && run.stderr.is_empty(), "{name}");
    }
}

#[test]
fn java_output_version_sets_the_jdk_api() {
    if classfile::Jdk::of_release(17).is_err() {
        return eprintln!("no JDK of release 17 or later: skipped");
    }
    let (run, wrote) = compile("release", &["-release:17"]);
    assert!(run.status.success() && wrote, "{}", String::from_utf8_lossy(&run.stderr));

    let newer = "object New {\n  def f(l: java.util.List[Int]) = l.getFirst()\n}\n";
    let (run, _) = compile_files("release-newer", &["-release:17"], &[("New.scala", newer)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("value getFirst is not a member of"), "{stderr}");
}
