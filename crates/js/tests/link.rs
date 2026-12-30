//! `scivolo-js --link` linking tests/programs/moderate in both modes, tests/js/users/paramforwarding
//! and contextbridges, tests/js/jsmodule as CommonJS and ES modules, and scala-cli `--js`
//! compiling tests/jvm/tastylib/user.scala against scivolo-js's output of its library.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The program linked in both modes.
const PROGRAM: &str = "tests/programs/moderate/moderate.scala";
/// The program linked as a module.
const MODULE: &str = "tests/js/jsmodule/jsmodule.scala";
/// The program linked as a script without `main`, beside the JavaScript file loading it.
const GLOBALS: &str = "tests/js/users/globals.scala";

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
    let run = scivolo(args, sources, &out);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    out
}

/// Runs scivolo-js from the repository root on `sources` into directory `out`, with `args` before
/// them.
fn scivolo(args: &[&str], sources: &[&str], out: &Path) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(root()).args(args).arg("-d").arg(out).args(sources);
    command.output().expect("running scivolo-js")
}

/// Runs `out/<file>` under node and requires it to print `check`, a file of the repository.
fn assert_prints(out: &Path, file: &str, check: &str) {
    let run = Command::new("node").arg(out.join(file)).output().expect("running node");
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
    ["scalajs-junit-test-runtime_2.13-1.23.0.jar", "scalajs-test-interface_2.13-1.23.0.jar"];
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
    assert_prints(&out, "main.js", JUNIT_CHECK);
}

/// A program whose JS classes pass a parameter on to a JS superclass's `val`, which dotty's
/// output fails on at run time (docs/upstream-bugs.md, 56).
const PARAM_FORWARDING: &str = "tests/js/users/paramforwarding.scala";

#[test]
fn js_classes_keep_parameters_passed_to_their_superclass() {
    if !can_link(&[]) {
        return;
    }
    let out = compile(&["--link", "fast"], &[PARAM_FORWARDING], "link-paramforwarding");
    assert_prints(&out, "main.js", "tests/js/users/paramforwarding.check");
}

/// A program whose classes implement methods with context function results by flattened ones, also
/// of 23 context parameters, and call one by `super`.
const CONTEXT_BRIDGES: &str = "tests/js/users/contextbridges.scala";

#[test]
fn bridges_of_context_function_results_return_closures() {
    if !can_link(&[]) {
        return;
    }
    let out = compile(&["--link", "fast"], &[CONTEXT_BRIDGES], "link-contextbridges");
    assert_prints(&out, "main.js", "tests/js/users/contextbridges.check");
}

#[test]
fn linked_programs_run_in_fast_and_full_mode() {
    if !can_link(&[]) {
        return;
    }
    for mode in ["fast", "full"] {
        let out = compile(&["--link", mode], &[PROGRAM], &format!("link-{mode}"));
        assert_prints(&out, "main.js", "tests/programs/moderate/moderate.check");
        for kept in ["moderate.sjsir", "moderate.class", "moderate.tasty"] {
            assert!(out.join(kept).exists(), "{mode}: {kept} removed by linking");
        }
    }
}

/// Three files, each calling macros of the one before, one of them in a macro implementation, and
/// one whose class extends a trait of the second.
const SAME_RUN_MACROS: [&str; 4] = [
    "tests/aot/samerunmacro/Base.scala",
    "tests/aot/samerunmacro/Chained.scala",
    "tests/aot/samerunmacro/Kept.scala",
    "tests/aot/samerunmacro/Main.scala",
];

/// Files calling macros of their run compile after the files that define them, as dotty suspends
/// them, with the Scala.js IR of all runs (#1138), and the class of a file that calls none gets the
/// members of its suspended trait (#1500).
#[test]
fn macros_called_in_their_run_expand_in_later_runs() {
    let out = compile(&[], &SAME_RUN_MACROS, "same-run-macros");
    for file in ["Base$.sjsir", "Chained$.sjsir", "Main$.sjsir", "Main.tasty"] {
        assert!(out.join("samerun").join(file).exists(), "{file} missing");
    }
    if !can_link(&[]) {
        return;
    }
    let out = compile(&["--link", "fast"], &SAME_RUN_MACROS, "link-same-run-macros");
    assert_prints(&out, "main.js", "tests/aot/samerunmacro/samerunmacro.check");
}

/// The export error of a file suspended for a macro of the run is reported, and that alone.
#[test]
fn export_errors_of_suspended_files_are_reported() {
    let mac =
        "import scala.quoted.*\nobject M { inline def m: Int = ${ i }; def i(using Quotes) = Expr(3) }\n";
    let suspended = "import scala.scalajs.js.annotation.JSExportTopLevel
trait T1 { val x = 3 }
object Bad { val k = M.m; @JSExportTopLevel(\"a b\") def f = 1 }
";
    let dir = root().join("tmp/js-test/suspended-error");
    std::fs::create_dir_all(&dir).expect("a test directory");
    let files = [("M.scala", mac), ("T.scala", suspended), ("A.scala", "class E1 extends T1\n")];
    let paths = files.map(|(file, text)| {
        std::fs::write(dir.join(file), text).expect("a source");
        format!("tmp/js-test/suspended-error/{file}")
    });
    let run = scivolo(&[], &paths.each_ref().map(String::as_str), &dir.join("out"));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let error = "T.scala:3:27: You may not export a getter or a setter to the top level";
    assert_eq!(stderr.matches(error).count(), 1, "{stderr}");
    assert!(!stderr.contains("the lowering does not support"), "{stderr}");
}

/// `scivolo-js --link fast --module-kind` links tests/js/jsmodule, a program without `main` that
/// exports to the top level and imports a JavaScript file beside it, into a module that node
/// `require`s (CommonJS) and `import`s (ES module) from the program's JavaScript files.
#[test]
fn linked_modules_are_loaded_from_node() {
    if !can_link(&[]) {
        return;
    }
    for (kind, driver) in [("CommonJSModule", "jsmodule.js"), ("ESModule", "jsmodule.mjs")] {
        let out = compile(&["--link", "fast", "--module-kind", kind], &[MODULE], &format!("module-{kind}"));
        for file in ["greeting.cjs", driver] {
            std::fs::copy(root().join(MODULE).with_file_name(file), out.join(file))
                .expect("copying a JS file");
        }
        assert_prints(&out, driver, "tests/js/jsmodule/jsmodule.check");
    }
}

/// `scivolo-js --link fast` links tests/js/users/globals.scala, without `main`, into a script
/// whose top-level exports are global variables of node's `vm` context.
#[test]
fn scripts_without_main_export_globals() {
    if !can_link(&[]) {
        return;
    }
    let out = compile(&["--link", "fast"], &[GLOBALS], "globals");
    std::fs::copy(root().join(GLOBALS).with_extension("js"), out.join("globals.js"))
        .expect("copying a JS file");
    assert_prints(&out, "globals.js", "tests/js/users/globals.check");
}

/// A link into a directory removes the files of an earlier link of another module kind, and
/// refuses to overwrite a file it did not write.
#[test]
fn links_replace_their_own_files_only() {
    if !can_link(&[]) {
        return;
    }
    let out = compile(&["--link", "fast", "--module-kind", "CommonJSModule"], &[GLOBALS], "relink");
    assert!(out.join("main.js").exists(), "no main.js");
    let es = scivolo(&["--link", "fast", "--module-kind", "ESModule"], &[GLOBALS], &out);
    assert!(es.status.success(), "{}", String::from_utf8_lossy(&es.stderr));
    assert!(out.join("main.mjs").exists() && !out.join("main.js").exists(), "main.js of the first link left");

    std::fs::write(out.join("main.js"), "// mine\n").expect("writing main.js");
    let clash = scivolo(&["--link", "fast"], &[GLOBALS], &out);
    assert!(!clash.status.success(), "main.js overwritten");
    assert!(String::from_utf8_lossy(&clash.stderr).contains("would overwrite main.js"));
    assert_eq!(std::fs::read_to_string(out.join("main.js")).expect("main.js"), "// mine\n");
    assert!(out.join("main.mjs").exists(), "the earlier link's main.mjs removed by a refused link");
}

/// The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
const SCALA_JS_CLI: &str = "1.22.0";

/// scala-cli 3.9.0 `--js` compiles and runs tests/jvm/tastylib/user.scala against the
/// directory scivolo-js writes tests/jvm/tastylib/tastylib.scala to, linked by scala-js-ld, when
/// it, the linker and a JDK are there; they must be under CI on macOS.
#[test]
fn scala_cli_compiles_a_user_of_the_output() {
    let linker = jsgen::link::linker();
    if !runs("scala-cli") || !runs("java") || linker.is_err() {
        assert!(
            !cfg!(target_os = "macos") || std::env::var_os("CI").is_none(),
            "no scala-cli, java or linker"
        );
        eprintln!("no scala-cli or java on the PATH, or no scala-js-ld: skipped");
        return;
    }
    let lib = compile(&[], &["tests/jvm/tastylib/tastylib.scala"], "users/lib");
    let dir = lib.parent().expect("a directory").to_owned();
    let run = Command::new("scala-cli")
        .args(["--power", "run", "-S", "3.9.0", "--js", "--js-version", libs::SCALA_JS, "--js-check-ir"])
        .args(["--js-cli-version", SCALA_JS_CLI, "--js-linker-path"])
        .arg(linker.expect("a linker"))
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
