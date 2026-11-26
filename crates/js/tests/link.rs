//! `scivolo-js --link` linking tests/programs/moderate in both modes, and scala-cli `--js`
//! compiling tests/jvm/tastylib/user.scala against scivolo-js's output of its library.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The program linked in both modes.
const PROGRAM: &str = "tests/programs/moderate/moderate.scala";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Tells whether `tool` runs.
fn runs(tool: &str) -> bool {
    Command::new(tool).arg("--version").output().is_ok_and(|o| o.status.success())
}

/// Compiles `sources` with scivolo-js from the repository root into `tmp/js-test/<out>`, with
/// `args` before them.
fn compile(args: &[&str], sources: &[&str], out: &str) -> PathBuf {
    let out = root().join("tmp/js-test").join(out);
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(root())
        .args(args)
        .arg("-d")
        .arg(&out)
        .args(sources)
        .output()
        .expect("running scivolo-js");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    out
}

/// Runs `out/main.js` under node and requires it to print `check`, a file of the repository.
fn assert_prints(out: &Path, check: &str) {
    let run = Command::new("node").arg(out.join("main.js")).output().expect("running node");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let expected = std::fs::read_to_string(root().join(check)).expect("a check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected);
}

/// Tells whether the linker, the Scala.js libraries, node and `jars` are there; they must be
/// under CI.
fn can_link(jars: &[PathBuf]) -> bool {
    let missing = match (jsgen::link::linker(), libs::scala_js_jars(), runs("node")) {
        (Err(e), _, _) | (_, Err(e), _) => Some(e),
        (_, _, false) => Some("no node".to_owned()),
        _ => jars.iter().find(|j| !j.exists()).map(|j| format!("no {}", j.display())),
    };
    if let Some(e) = &missing {
        assert!(std::env::var_os("CI").is_none(), "{e}");
        eprintln!("{e} (`just fetch-scala-js-ld fetch-libs`): skipped");
    }
    missing.is_none()
}

/// A JUnit program, its Scala.js JUnit jars and its output.
const JUNIT: &str = "tests/js/junit/junit.scala";
const JUNIT_JARS: [&str; 2] =
    ["scalajs-junit-test-runtime_2.13-1.22.0.jar", "scalajs-test-interface_2.13-1.22.0.jar"];
const JUNIT_CHECK: &str = "tests/js/junit/junit.check";

#[test]
fn a_junit_program_links_with_its_classpath() {
    let jars: Vec<PathBuf> = JUNIT_JARS.iter().map(|j| root().join("ref/libs").join(j)).collect();
    if !can_link(&jars) {
        return;
    }
    let mut args = vec!["--link", "fast", "--main-class", "junittests.Runner"];
    let jars: Vec<String> = jars.iter().map(|j| j.display().to_string()).collect();
    for jar in &jars {
        args.extend(["--cp", jar.as_str()]);
    }
    let out = compile(&args, &[JUNIT], "link-junit");
    assert_prints(&out, JUNIT_CHECK);
}

#[test]
fn linked_programs_run_in_fast_and_full_mode() {
    if !can_link(&[]) {
        return;
    }
    for mode in ["fast", "full"] {
        let out = compile(&["--link", mode], &[PROGRAM], &format!("link-{mode}"));
        assert_prints(&out, "tests/programs/moderate/moderate.check");
        for kept in ["moderate.sjsir", "moderate.class", "moderate.tasty"] {
            assert!(out.join(kept).exists(), "{mode}: {kept} removed by linking");
        }
    }
}

/// scala-cli 3.9.0 `--js` compiles and runs tests/jvm/tastylib/user.scala against the
/// directory scivolo-js writes tests/jvm/tastylib/tastylib.scala to, when it and a JDK are on
/// the PATH; they must be under CI on macOS.
#[test]
fn scala_cli_compiles_a_user_of_the_output() {
    if !runs("scala-cli") || !runs("java") {
        assert!(!cfg!(target_os = "macos") || std::env::var_os("CI").is_none(), "no scala-cli or java");
        eprintln!("no scala-cli or java on the PATH: skipped");
        return;
    }
    let lib = compile(&[], &["tests/jvm/tastylib/tastylib.scala"], "users/lib");
    let dir = lib.parent().expect("a directory").to_owned();
    let run = Command::new("scala-cli")
        .args(["--power", "run", "-S", "3.9.0", "--js", "--js-version", libs::SCALA_JS, "--js-check-ir"])
        .args(["--server=false", "--quiet", "--workspace"])
        .arg(dir.join("ws"))
        .arg("--jar")
        .arg(&lib)
        .arg(root().join("tests/jvm/tastylib/user.scala"))
        .output()
        .expect("running scala-cli");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(root().join("tests/js/users/user.check")).expect("user.check");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
