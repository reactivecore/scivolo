//! Class path macros that use classes of files compiled again, whose class files sbt deleted from the
//! output directory before (#1389).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Defines macros that only quote class `Data`: `made`, `wrapped` through another macro of the
/// class path in its implementation, and `label`, which does not name the class.
const QUOTING: &str = "import scala.quoted.*
object Macros {
  inline def made: Data = ${ madeImpl }
  def madeImpl(using Quotes): Expr[Data] = '{ new Data(1) }
  inline def label: String = ${ labelImpl }
  def labelImpl(using Quotes): Expr[String] = Expr(\"label\")
}
";

/// Defines a macro whose implementation has an expansion of `Macros.made`.
const NESTED: &str = "import scala.quoted.*
object Nested {
  inline def wrapped: Data = ${ impl }
  def impl(using Quotes): Expr[Data] = { val inner: Expr[Data] = '{ Macros.made }; inner }
}
";

/// Defines a macro that makes a `Data` while it runs and counts its calls.
const RUNNING: &str = "import scala.quoted.*
object Macros {
  inline def size: Int = ${ sizeImpl }
  def sizeImpl(using Quotes): Expr[Int] = Expr(new Data(1).size)
}
";

/// The source of class `Data` with members `members` and the program `Data` that prints `shown`.
fn data(members: &str, shown: &str) -> String {
    format!(
        "class Data(val n: Int) {{ {members} }}
object Data {{ def main(args: Array[String]): Unit = println({shown}) }}
"
    )
}

/// A project directory whose output is on its own class path, as sbt compiles.
struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/recompiled-classes");
        let dir = root.join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("out")).expect("a test directory");
        Project(dir)
    }

    /// Compiles `files`, each its name and text, after deleting the output of the classes `edited`.
    fn compile(&self, edited: &[&str], files: &[(&str, &str)]) -> Output {
        for class in edited {
            for file in [format!("{class}.class"), format!("{class}$.class"), format!("{class}.tasty")] {
                let _ = std::fs::remove_file(self.0.join("out").join(file));
            }
        }
        files.iter().for_each(|(file, text)| std::fs::write(self.0.join(file), text).expect("a source"));
        let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        run.current_dir(&self.0).args(["--no-javac", "--cp", "out", "-d", "out"]);
        run.args(files.iter().map(|(file, _)| file)).output().expect("scivolo-jvm runs")
    }

    /// `compile`, which must accept the files.
    fn compiles(&self, edited: &[&str], files: &[(&str, &str)]) {
        let run = self.compile(edited, files);
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    }

    /// Runs object `main` of the output: what it prints.
    fn prints(&self, main: &str) -> String {
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs/scala-library-3.9.0.jar");
        let classpath = format!("{}:{}", self.0.join("out").display(), library.display());
        let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
        let run = run.expect("java");
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        String::from_utf8(run.stdout).expect("UTF-8")
    }
}

/// The macro's quote gives the new class in each round, whose only file calls it, also through a
/// macro of the class path whose implementation calls it.
#[test]
fn a_macro_that_quotes_a_recompiled_class_expands_each_round() {
    let project = Project::new("quoted");
    let shown = "(Macros.made.show, Nested.wrapped.show, Macros.label)";
    let first = data("def show: Int = n", shown);
    project.compiles(&[], &[("Macros.scala", QUOTING), ("Nested.scala", NESTED), ("Data.scala", &first)]);
    assert_eq!(project.prints("Data"), "(1,1,label)\n");

    for added in [10, 20] {
        let next = data(&format!("def show: Int = n + {added}; def more{added}: Int = 0"), shown);
        project.compiles(&["Data"], &[("Data.scala", &next)]);
        assert_eq!(project.prints("Data"), format!("({0},{0},label)\n", added + 1));
    }
}

/// A macro that makes an object of the class runs the code of the new one in the files compiled
/// again with it, as sbt's second round does.
#[test]
fn a_macro_that_runs_a_recompiled_class_runs_the_new_one() {
    let project = Project::new("running");
    let user = "object Use { def main(args: Array[String]): Unit = println(Macros.size) }\n";
    let sized = |size: &str| data(&format!("def size: Int = {size}"), "0");
    project.compiles(&[], &[("Macros.scala", RUNNING), ("Data.scala", &sized("n + 1")), ("Use.scala", user)]);
    assert_eq!(project.prints("Use"), "2\n");

    for size in [6, 7] {
        let edited = sized(&format!("n + {size}"));
        project.compiles(&["Data", "Use"], &[("Use.scala", user), ("Data.scala", &edited)]);
        assert_eq!(project.prints("Use"), format!("{}\n", size + 1));
    }
}

/// A type of a package object on the class path stays beside an object of the package of its name
/// that is compiled again, as `type STM` and `object STM` of ZIO.
#[test]
fn a_type_of_a_package_object_stays_beside_a_recompiled_object() {
    let project = Project::new("package-object");
    let types = "package object stm { type Tx[+A] = List[A] }\n";
    let object = "package stm
object Tx {
  def twice(e: Tx[Int]): stm.Tx[Int] = e ++ e
  def main(args: Array[String]): Unit = println(twice(List(1)))
}
";
    project.compiles(&[], &[("package.scala", types), ("Tx.scala", object)]);
    project.compiles(&["stm/Tx"], &[("Tx.scala", object)]);
    assert_eq!(project.prints("stm.Tx"), "List(1, 1)\n");
}

/// A class compiled again hides the object of its name in a package object on the class path:
/// `Tx(1)` is its constructor proxy, as with dotty.
#[test]
fn a_recompiled_class_hides_the_object_of_a_package_object() {
    let project = Project::new("package-object-proxy");
    let types = "package object stm { object Tx { def apply(i: Int): String = \"object\" } }\n";
    project.compiles(&[], &[("package.scala", types)]);
    let class = "package stm\nclass Tx(val i: Int) { override def toString = \"class\" }\n";
    let main = "object Use { def main(args: Array[String]): Unit = println(stm.Tx(1)) }\n";
    project.compiles(&[], &[("Tx.scala", class), ("Use.scala", main)]);
    assert_eq!(project.prints("Use"), "class\n");
}

/// A class in a quote whose method names a recompiled object has that method in the program, never
/// one that throws (`UNSUPPORTED_PREFIX`), as a macro that derives a type class instance does.
#[test]
fn a_quoted_class_that_uses_a_recompiled_object_keeps_its_methods() {
    let project = Project::new("quoted-class");
    let mac = "import scala.quoted.*
trait Show { def s: String }
object Show {
  inline def derived: Show = ${ impl }
  def impl(using Quotes): Expr[Show] = '{ new Show { def s: String = Data.name } }
}
";
    let named = |name: &str| {
        format!(
            "object Data {{
  def name = \"{name}\"
  def main(args: Array[String]): Unit = println(Show.derived.s)
}}
"
        )
    };
    project.compiles(&[], &[("Show.scala", mac), ("Data.scala", &named("a"))]);
    project.compiles(&["Data"], &[("Data.scala", &named("b"))]);
    assert_eq!(project.prints("Data"), "b\n");
}

/// A quote that no longer fits the class is refused, as dotty rejects it ("wrong number of
/// arguments at inlining"), and a macro that runs a class of its only caller, which dotty cannot
/// suspend either.
#[test]
fn a_macro_that_no_longer_fits_a_recompiled_class_is_refused() {
    let project = Project::new("changed");
    let shown = "Macros.made.n";
    project.compiles(&[], &[("Macros.scala", QUOTING), ("Data.scala", &data("", shown))]);
    let changed = data("", shown).replace("val n: Int", "val n: Long, val m: Int = 3");
    let run = project.compile(&["Data"], &[("Data.scala", &changed)]);
    assert!(!run.status.success(), "a call of the old constructor accepted");

    let project = Project::new("cyclic");
    let sized = data("def size: Int = n", "0");
    project.compiles(&[], &[("Macros.scala", RUNNING), ("Data.scala", &sized)]);
    let calling = data("def size: Int = n", "Macros.size");
    let run = project.compile(&["Data"], &[("Data.scala", &calling)]);
    assert!(!run.status.success(), "a macro that needs the class of the file calling it accepted");
}
