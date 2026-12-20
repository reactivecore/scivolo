//! Macros of a run of scivolo-js whose older versions are in the output directory on the class path.

use std::path::Path;
use std::process::{Command, Output};

/// Defines macro `M.v`, which gives `n`.
fn mac(n: i32) -> String {
    format!(
        "import scala.quoted.*\nobject M {{ inline def v: Int = ${{ impl }}; \
         def impl(using Quotes): Expr[Int] = Expr({n}) }}\n"
    )
}

/// Defines a macro whose implementation calls `M.v`.
const OTHER: &str = "import scala.quoted.*\nobject B { inline def v: Int = ${ impl }; \
                     def impl(using Quotes): Expr[Int] = Expr(M.v + 100) }\n";

/// Compiles `files` of `dir` into its directory out, which is on the class path.
fn compile(dir: &Path, files: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    run.current_dir(dir).args(["--cp", "out", "-d", "out"]).args(files).output().expect("scivolo-js runs")
}

/// Compiling M.scala and its caller again takes the new `M.v`; with a call of `B.v` too, whose file
/// is not compiled again and loads the old `M`, the run is refused rather than expanding the old
/// `M.v`, where dotty expands the new one (#1138).
#[test]
fn macros_of_the_run_never_expand_in_an_older_version() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test/stale-macros");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).expect("a source");
    write("M.scala", &mac(2));
    write("B.scala", OTHER);
    write("Use.scala", "object Use { val x = M.v }\n");
    let run = compile(&dir, &["M.scala", "B.scala", "Use.scala"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    write("M.scala", &mac(3));
    let run = compile(&dir, &["M.scala", "Use.scala"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    write("M.scala", &mac(4));
    write("Use.scala", "object Use { val x = (M.v, B.v) }\n");
    let run = compile(&dir, &["M.scala", "Use.scala"]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("that load an older version of them") && stderr.contains("M$"), "{stderr}");

    let run = compile(&dir, &["M.scala", "B.scala", "Use.scala"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}
