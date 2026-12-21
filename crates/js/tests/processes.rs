//! A run of scivolo-js in several processes (`--processes`) writes what one process writes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Files whose output reads another file's facade, trait and case class.
const PROGRAM: [(&str, &str); 3] = [
    (
        "Facade.scala",
        "package p\nimport scala.scalajs.js\nimport scala.scalajs.js.annotation.*\n\
         @js.native @JSGlobal(\"Math\")\nobject JsMath extends js.Object:\n  def max(a: Double, b: Double): Double = js.native\n\
         trait Opts extends js.Object:\n  val size: js.UndefOr[Int] = js.undefined\n",
    ),
    (
        "Shapes.scala",
        "package p\ntrait Named:\n  println(\"named\")\n  def name: String = \"n\"\ncase class Circle(r: Double) extends Named\n",
    ),
    (
        "Main.scala",
        "package p\nobject Main:\n  def main(args: Array[String]): Unit =\n    println(JsMath.max(Circle(1).r, 2) + Circle(3).name)\n",
    ),
];

/// The files under `dir` by their path from it, with their bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            found.extend(files(&path).into_iter().map(|(file, bytes)| (format!("{name}/{file}"), bytes)));
        } else {
            found.insert(name, std::fs::read(&path).expect("an output file"));
        }
    }
    found
}

/// Files each calling macros of the one before, so that a run of one process compiles them in
/// three runs.
const MACROS: [(&str, &str); 3] = [
    (
        "A.scala",
        "package q\nimport scala.quoted.*\nobject A:\n  inline def a: Int = ${ impl }\n  \
         def impl(using Quotes): Expr[Int] = Expr(10)\n",
    ),
    (
        "B.scala",
        "package q\nimport scala.quoted.*\nobject B:\n  val x = A.a\n  inline def b: Int = ${ impl }\n  \
         def impl(using Quotes): Expr[Int] = Expr(A.a * 2)\n",
    ),
    (
        "Main.scala",
        "package q\nobject Main:\n  def main(args: Array[String]): Unit = println((A.a, B.b, B.x))\n",
    ),
];

#[test]
fn writes_the_ir_and_classes_of_one_process() {
    assert_same_output("processes", &PROGRAM, "p/Main$.sjsir");
}

/// A group that suspends files for macros of the run compiles again with all bodies (#1138).
#[test]
fn writes_the_ir_and_classes_of_macros_of_the_run() {
    assert_same_output("processes-macros", &MACROS, "q/Main$.sjsir");
}

/// Compiles the files `program` in tmp/js-test/`name` in one process and in three and checks that
/// both write the same files, `expected` among them, and nothing beside the outputs.
fn assert_same_output(name: &str, program: &[(&str, &str)], expected: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("a source directory");
    let paths: Vec<PathBuf> = program
        .iter()
        .map(|(file, text)| {
            std::fs::write(dir.join("src").join(file), text).expect("a source");
            dir.join("src").join(file)
        })
        .collect();
    for processes in ["1", "3"] {
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
            .args(["--processes", processes, "-d"])
            .arg(dir.join(format!("out-{processes}")))
            .args(&paths)
            .output()
            .expect("scivolo-js runs");
        assert!(run.status.success(), "{processes}: {}", String::from_utf8_lossy(&run.stderr));
    }
    let (one, three) = (files(&dir.join("out-1")), files(&dir.join("out-3")));
    let left = std::fs::read_dir(&dir).expect("the test directory").count();
    assert_eq!(left, ["src", "out-1", "out-3"].len(), "files beside the outputs");
    assert!(one.contains_key(expected), "{:?}", one.keys());
    assert_eq!(one.keys().collect::<Vec<_>>(), three.keys().collect::<Vec<_>>());
    let differing: Vec<&String> = one.keys().filter(|f| one[*f] != three[*f]).collect();
    assert!(differing.is_empty(), "{differing:?}");
}
