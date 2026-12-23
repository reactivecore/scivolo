//! Macros of a run of scivolo-jvm whose older versions are in the output directory on the class path.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Defines macro `M.v`, which gives `n`, method `M.helper`, also `n`, and a class for `H` to extend.
fn mac(n: i32) -> String {
    format!(
        "import scala.quoted.*\nobject M {{ inline def v: Int = ${{ impl }}; \
         def impl(using Quotes): Expr[Int] = Expr({n}); def helper: Int = {n}; \
         class Base {{ val unused = 0; def base: Int = {n} }} }}\n"
    )
}

/// Defines a macro whose implementation has an expansion of `M.v`.
const EXPANDED: &str = "import scala.quoted.*\nobject B { val x = M.v; inline def v: Int = ${ impl }; \
                        def impl(using Quotes): Expr[Int] = Expr(M.v + 100) }\n";

/// Defines a macro whose implementation calls `M.helper` and a class that extends `M.Base`.
const CALLING: &str = "import scala.quoted.*\nclass D extends M.Base\n\
                       object H { inline def v: Int = ${ impl }; \
                       def impl(using Quotes): Expr[Int] = Expr(M.helper * 10 + D().base) }\n";

/// Defines a macro whose module keeps values of the old `M`: a number, a function and an object.
const KEEPING: &str = "import scala.quoted.*\nclass D extends M.Base\n\
                       object H { val kept = M.helper; val f = () => M.helper; val d = D(); \
                       inline def v: Int = ${ impl }; def impl(using Quotes): Expr[Int] = \
                       Expr(kept * 1000 + f() * 100 + d.base * 10 + M.helper) }\n";

/// Compiles `files` of `dir` into its directory out, which is on the class path.
fn compile(dir: &Path, files: &[&str]) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let run = run.current_dir(dir).args(["--no-javac", "--cp", "out", "-d", "out"]).args(files).output();
    let run = run.expect("scivolo-jvm runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// What object `U` of `dir`'s output prints.
fn printed(dir: &Path) -> String {
    let library = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", dir.join("out").display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).expect("UTF-8")
}

/// Compiles `M`, `other` and the caller `U` of `calls`, then a new `M` and `U` again; what `U` prints.
fn recompiled(name: &str, other: &str, calls: &str) -> String {
    recompiled_in(name, other, calls, &[&["M.scala", "U.scala"]])
}

/// Compiles `M`, `other` and the caller `U` of `calls`, then each of `runs` after `M` gives 3; what
/// `U` prints.
fn recompiled_in(name: &str, other: &str, calls: &str, runs: &[&[&str]]) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/stale-macros").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).expect("a test directory");
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).expect("a source");
    write("M.scala", &mac(2));
    write("Other.scala", other);
    write("U.scala", &format!("object U {{ def main(args: Array[String]): Unit = println({calls}) }}\n"));
    compile(&dir, &["M.scala", "Other.scala", "U.scala"]);

    write("M.scala", &mac(3));
    runs.iter().for_each(|files| compile(&dir, files));
    printed(&dir)
}

/// The new `M.v` expands although reading `B` from its TASTy expanded the old one for `B.impl`,
/// which keeps it, as with dotty (#1151).
#[test]
fn a_recompiled_macro_expands_in_its_new_version() {
    assert_eq!(recompiled("expanded", EXPANDED, "(M.v, B.v, B.x)"), "(3,102,2)\n");
}

/// With `M` and `U` compiled apart, `B.impl` from the class directory runs the new `M.v`; dotty
/// runs the old expansion of `B`'s class file and prints `(3,102,2)` (ADR 0130, case 1, #1213).
#[test]
fn a_macro_on_the_class_path_runs_the_new_version_of_a_macro_it_calls() {
    let runs: &[&[&str]] = &[&["M.scala"], &["U.scala"]];
    assert_eq!(recompiled_in("apart", EXPANDED, "(M.v, B.v, B.x)", runs), "(3,103,2)\n");
}

/// The new `M.v` expands although `H.impl` has run the old `M.helper`, and `H.impl` runs the new one
/// in the second run; dotty expands the old `M.v` there (`docs/upstream-bugs.md`).
#[test]
fn a_recompiled_macro_replaces_the_version_a_macro_has_run() {
    assert_eq!(recompiled("calling", CALLING, "(H.v, M.v)"), "(33,3)\n");
}

/// The modules of the class path start again with the new `M`, so that no expansion mixes values of
/// both versions (#1151).
#[test]
fn modules_keep_no_value_of_a_replaced_version() {
    assert_eq!(recompiled("keeping", KEEPING, "(H.v, M.v)"), "(3333,3)\n");
}

/// The new versions of `macrolib.Macros` and `macrolib.Inherited` run although macros.jar on the
/// `--macro-cp` has NIR of the old ones, one of which `H.impl` calls (#1151).
#[test]
fn recompiled_macros_replace_those_of_the_macro_classpath() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jar = root.join("tests/macros/lib/macros.jar");
    let dir = root.join("tmp/jvm-test/stale-macros/macro-cp");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).expect("a test directory");
    let sources = [
        (
            "H.scala",
            "import scala.quoted.*\nobject H { inline def v: Int = ${ impl }; \
             def impl(using Quotes): Expr[Int] = Expr(macrolib.Inherited.firstPlusOne) }\n",
        ),
        (
            "New.scala",
            "package macrolib\nimport scala.quoted.*\nobject Inherited { def firstPlusOne: Int = 12 }\n\
             object Macros { inline def twice(inline x: Int): Int = ${ twiceImpl('x) }; \
             def twiceImpl(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x * 3 } }\n",
        ),
        (
            "U.scala",
            "object U { def main(args: Array[String]): Unit = println((H.v, macrolib.Macros.twice(3))) }\n",
        ),
    ];
    sources.iter().for_each(|(file, text)| std::fs::write(dir.join(file), text).expect("a source"));
    let jar = jar.to_str().expect("a path");
    let macro_cp = ["--macro-cp", jar, "--cp", jar];
    compile(&dir, &[&macro_cp[..], &["H.scala"]].concat());
    compile(&dir, &[&macro_cp[..], &["New.scala", "U.scala"]].concat());
    assert_eq!(printed(&dir), "(12,9)\n");
}
