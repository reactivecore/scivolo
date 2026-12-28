//! Macro arguments with lambdas and with code of a library's inline methods, the macros compiled in
//! the same run and before.

use std::path::Path;
use std::process::{Command, Output};

/// Defines a macro that splices its by-name argument and its other argument into one call.
const PROXY: &str = "import scala.quoted.*
def proxy[A](value: => A)(other: A): A = value
object M:
  def impl[A: Type](v: Expr[A])(o: Expr[A])(using Quotes): Expr[A] = '{ proxy[A]($v)($o) }
  inline def smart[A](inline value: => A)(inline other: A): A = ${ impl('value)('other) }
";

/// Calls the macro of [`PROXY`] in a lambda in a by-name argument, with lambdas that capture the
/// lambda's parameter in both arguments.
const PROXY_USE: &str = "def byName[A](x: => A): A = x
def one(f: Int => List[Int]): List[Int] = f(1)
@main def run(): Unit =
  println(byName { one { n => M.smart(Nil)(List(1).map(x => x + n)) } })
  println(byName { one { n => M.smart(List(1).map(x => x + n))(Nil) } })
";

/// Defines inline methods and a macro giving the source file and offsets of its argument.
const POSITION: &str = "import scala.quoted.*
object L { inline def attempt(inline code: => Int): Int = try code + 1 catch { case t: Throwable => 0 } }
object P:
  def impl(v: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def body(t: Term): Term = t match
      case Inlined(_, _, e) => body(e)
      case Typed(e, _) => body(e)
      case e => e
    val p = body(v.asTerm).pos
    Expr(s\"${p.sourceFile.name} ${p.start} ${p.end}\")
  inline def where(inline v: Int): String = ${ impl('v) }
";

/// Runs scivolo-jvm on `files` of `dir` into its directory `out`, with `cp` on the class path.
fn compile(dir: &Path, out: &str, cp: &str, files: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(dir).args(["--no-javac", "--cp", cp, "-d", out]).args(files);
    run.output().expect("scivolo-jvm runs")
}

/// `compile`, which must accept the files.
fn compiles(dir: &Path, out: &str, cp: &str, files: &[&str]) {
    let run = compile(dir, out, cp, files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// What `run` of the classes in `classes` of `dir` prints.
fn printed(dir: &Path, classes: &[&str]) -> String {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs/scala-library-3.9.0.jar");
    let mut classpath: Vec<String> = classes.iter().map(|c| dir.join(c).display().to_string()).collect();
    classpath.push(library.display().to_string());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath.join(":"), "run"]).output();
    let run = run.expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).expect("UTF-8")
}

/// Compiles library `Lib.scala` of text `lib` and `Use.scala` of text `code` in one run and in two:
/// `run` prints `expected` in both.
fn prints_in_one_run_and_two(name: &str, lib: &str, code: &str, expected: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/inlined-arguments").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for out in ["one", "lib", "use"] {
        std::fs::create_dir_all(dir.join(out)).expect("a test directory");
    }
    std::fs::write(dir.join("Lib.scala"), lib).expect("Lib.scala");
    std::fs::write(dir.join("Use.scala"), code).expect("Use.scala");

    compiles(&dir, "one", "one", &["Lib.scala", "Use.scala"]);
    assert_eq!(printed(&dir, &["one"]), expected, "{name} in one run");
    compiles(&dir, "lib", "lib", &["Lib.scala"]);
    compiles(&dir, "use", "lib", &["Use.scala"]);
    assert_eq!(printed(&dir, &["use", "lib"]), expected, "{name} in two runs");
}

/// A lambda in a macro's argument belongs to the definition around the macro's call and captures
/// its parameter, also where a by-name argument holds the call; dotty prints the same (#1390).
#[test]
fn lambdas_in_macro_arguments_capture_the_parameters_around_the_call() {
    prints_in_one_run_and_two("lambdas", PROXY, PROXY_USE, "List()\nList(2)\n");
}

/// A tree that an inline method of a library gave a macro's argument has the position in the
/// library's source, as with dotty (#1392).
#[test]
fn code_of_inline_methods_in_macro_arguments_keeps_its_source() {
    let code = "@main def run(): Unit = println(P.where(L.attempt(1)))\n";
    prints_in_one_run_and_two("positions", POSITION, code, "Lib.scala 80 125\n");
}

/// Code that the inline methods of two library files give an argument is refused where the file of
/// a tree is not known, never placed in the wrong file.
#[test]
fn code_of_several_library_files_has_no_position() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/inlined-arguments/nested");
    let _ = std::fs::remove_dir_all(&dir);
    for out in ["lib", "use"] {
        std::fs::create_dir_all(dir.join(out)).expect("a test directory");
    }
    let outer = "object O { inline def both(inline x: Int): Int = L.attempt(x + 2) }\n";
    let code = "@main def run(): Unit = println(P.where(O.both(1)))\n";
    for (file, text) in [("Lib.scala", POSITION), ("Outer.scala", outer), ("Use.scala", code)] {
        std::fs::write(dir.join(file), text).expect("a source");
    }
    compiles(&dir, "lib", "lib", &["Lib.scala", "Outer.scala"]);
    let run = compile(&dir, "use", "lib", &["Use.scala"]);
    let err = String::from_utf8_lossy(&run.stderr);
    assert!(err.contains("a position outside the sources of the unit"), "{err}");
}
