//! scivolo-js's exit status, output and error output on a program with a warning, under the
//! options that make warnings fatal or not.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A program dotty -scalajs warns of once, on line 2.
const WARNED: &str = "object Color extends Enumeration {\n  val c = { println(); Value }\n}\n";
/// The beginning of the warning on `WARNED`.
const WARNING: &str = "warning: W.scala:2:23: Could not transform call to scala.Enumeration.Value.";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `WARNED` in `tmp/js-test/warnings/<name>` with scivolo-js under `options`; tells
/// whether it wrote IR.
fn compile(name: &str, options: &[&str]) -> (Output, bool) {
    let dir = root().join("tmp/js-test/warnings").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    std::fs::write(dir.join("W.scala"), WARNED).expect("a source file");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(&dir).args(options.iter().map(|o| format!("--scalac-option={o}")));
    let run = command.args(["-d", "out", "W.scala"]).output().expect("running scivolo-js");
    (run, dir.join("out/Color$.sjsir").exists())
}

#[test]
fn warnings_fail_a_run_only_under_werror_and_wconf_rules_are_refused() {
    let cases: [(&str, &[&str], bool, &str); 4] = [
        ("plain", &[], true, ""),
        ("werror", &["-Werror"], false, "No warnings can be incurred under -Werror"),
        ("wconf-error", &["-Wconf:cat=deprecation:e"], false, lower::UNSUPPORTED_FATAL_WARNINGS),
        ("wconf-silent", &["-Werror", "-Wconf:any:s"], false, lower::UNSUPPORTED_FATAL_WARNINGS),
    ];
    for (name, options, success, last) in cases {
        let (run, wrote) = compile(name, options);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!((run.status.success(), wrote), (success, success), "{name}: {stderr}");
        assert!(stderr.starts_with(WARNING) && stderr.trim_end().ends_with(last), "{name}: {stderr}");
    }
    let (run, wrote) = compile("nowarn", &["-Werror", "-nowarn"]);
    assert!(run.status.success() && wrote && run.stderr.is_empty());
}
