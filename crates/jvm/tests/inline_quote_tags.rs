//! tests/jvm/inlinequotetags: quotes of inline methods with a `Type[T]` using parameter (#1313)
//! or without one (#1326), inlined into macro implementations, find the caller's `Type[T]` with
//! the inline methods on the class path and in the same run. The check is dotty 3.9.0's output.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn no_java() -> bool {
    let missing = Command::new("java").arg("-version").output().is_err();
    if missing {
        eprintln!("no java on the PATH: not run");
    }
    missing
}

/// Compiles files `names` of tests/jvm/inlinequotetags into `out` with `classpath` as its class path.
fn compile(out: &Path, classpath: Option<&Path>, names: &[&str]) {
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("-d").arg(out);
    if let Some(dir) = classpath {
        scivolo.arg("--cp").arg(dir);
    }
    let sources = names.iter().map(|name| root().join("tests/jvm/inlinequotetags").join(name));
    let run = scivolo.args(sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Runs the program of class directories `dirs` and compares its output with the check.
fn assert_prints_the_check(dirs: &[&Path]) {
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath =
        std::env::join_paths(dirs.iter().copied().chain([library.as_path()])).expect("a class path");
    let java = Command::new("java").arg("-cp").arg(classpath).arg("inlinequotetags").output().expect("java");
    let check =
        std::fs::read_to_string(root().join("tests/jvm/inlinequotetags/use.check")).expect("the check");
    assert_eq!(String::from_utf8_lossy(&java.stdout), check, "{}", String::from_utf8_lossy(&java.stderr));
}

#[test]
fn inlined_type_quotes_find_the_type_of_the_macro_with_the_inline_methods_on_the_class_path() {
    if no_java() {
        return;
    }
    let dir = root().join("tmp/jvm-test/inlinequotetags");
    let _ = std::fs::remove_dir_all(&dir);
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    compile(&lib, None, &["Lib.scala"]);
    compile(&out, Some(&lib), &["Macros.scala", "Use.scala"]);
    assert_prints_the_check(&[&out, &lib]);
}

#[test]
fn inlined_type_quotes_find_the_type_of_the_macro_in_one_run() {
    if no_java() {
        return;
    }
    let out = root().join("tmp/jvm-test/inlinequotetags-one-run");
    let _ = std::fs::remove_dir_all(&out);
    compile(&out, None, &["Lib.scala", "Macros.scala", "Use.scala"]);
    assert_prints_the_check(&[&out]);
}

/// The type quote of `listOf` and the term quotes of `emptyOf` and `typed` inlined where no
/// `Type[T]` is given are dotty 3.9.0's E202s: at the call, and at the call's type argument; so is
/// the type quote of `passed`, whose explicitly passed `Type` is not in scope of the expansion.
#[test]
fn inlined_quotes_without_a_type_at_the_call_are_e202s_there() {
    let dir = root().join("tmp/jvm-test/inlinequotetags-missing");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let source = dir.join("Missing.scala");
    let text = "import scala.quoted.*\n\
                object M {\n  inline def listOf[T](using Quotes): String =\n    Type.show[List[T]]\n\
                \x20 inline def emptyOf[T](using Quotes): Expr[Option[T]] =\n    '{ Option.empty[T] }\n\
                \x20 inline def typed[T](using Quotes): Expr[List[T]] =\n    '{ (Nil: List[T]) }\n\
                \x20 inline def passed[T](using Type[T], Quotes): String =\n    Type.show[List[T]]\n}\n\
                object Z {\n  def noneImpl[T](using Quotes): Expr[String] = Expr(M.listOf[T])\n\
                \x20 def termImpl[T](using Quotes): Expr[Option[T]] = M.emptyOf[T]\n\
                \x20 def typedImpl[T](using Quotes): Expr[List[T]] = M.typed[T]\n\
                \x20 def passedImpl[T](t: Type[T])(using Quotes): Expr[String] =\n    Expr(M.passed[T](using t, summon[Quotes]))\n}\n";
    std::fs::write(&source, text).expect("a source");
    let report = dir.join("report.tsv");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--no-javac", "--report"])
        .arg(&report)
        .arg("-d")
        .arg(dir.join("out"))
        .arg(&source)
        .output()
        .expect("running scivolo-jvm");
    assert!(!run.status.success());
    let records = std::fs::read_to_string(&report).expect("a report");
    let problems: Vec<Vec<&str>> =
        records.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|r| r[0] == "problem").collect();
    let positions: Vec<&[&str]> = problems.iter().map(|p| &p[3..5]).collect();
    assert_eq!(positions, [["13", "53"], ["14", "61"], ["15", "58"], ["17", "20"]], "{records}");
    let text = "Reference to T within quotes requires a given scala.quoted.Type[T] in scope";
    assert!(problems.iter().all(|p| p[7] == "E202" && p[8].starts_with(text)), "{records}");
}
