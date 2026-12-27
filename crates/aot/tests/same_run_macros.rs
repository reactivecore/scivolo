//! Macros defined and called in one run of `scivolo-aot -d`: the calling files compiled after the
//! others, as dotty suspends them (#1138).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A class path macro counting its expansions in a module.
const COUNTING_LIB: &str = "package lib
import scala.quoted.*
object Lib:
  var n = 0
  inline def one: Int = ${ oneImpl }
  def oneImpl(using Quotes): Expr[Int] = { n += 1; Expr(n) }
";

/// Calls the class path macro and defines a macro.
const FIRST: &str = "package app
import scala.quoted.*
object A:
  val fromLib: Int = lib.Lib.one
  inline def ma: Int = ${ maImpl }
  def maImpl(using Quotes): Expr[Int] = Expr(10)
";

/// Defines a macro whose implementation calls the one of [`FIRST`].
const SECOND: &str = "package app
import scala.quoted.*
object B:
  inline def mb: Int = ${ mbImpl }
  def mbImpl(using Quotes): Expr[Int] = Expr(A.ma * 2)
";

/// Calls the macros of all files.
const THIRD: &str = "package app
object Main:
  def main(args: Array[String]): Unit = println((lib.Lib.one, B.mb, A.ma, A.fromLib))
";

/// The files of the chain.
const CHAIN: [(&str, &str); 3] = [("A.scala", FIRST), ("B.scala", SECOND), ("Main.scala", THIRD)];

/// Writes `sources` (file name, text) into a fresh directory tmp/aot-test/same-run/`name`; the
/// directory.
fn sources(name: &str, sources: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/aot-test/same-run").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for (file, text) in sources {
        std::fs::write(dir.join(file), text).expect("a source file");
    }
    dir
}

/// Runs scivolo-aot in `dir` with `args`.
fn aot(dir: &Path, args: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    run.current_dir(dir).args(args).output().expect("running scivolo-aot")
}

fn assert_success(run: &Output) {
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// What the executable of main class `main` in the NIR of class path `cp` of `dir` prints.
fn output_of(dir: &Path, cp: &[&str], main: &str) -> String {
    let mut args: Vec<&str> = cp.iter().flat_map(|entry| ["--cp", entry]).collect();
    args.extend(["--main", main, "-o", "main.bin"]);
    assert_success(&aot(dir, &args));
    let run = Command::new(dir.join("main.bin")).output().expect("running the executable");
    assert_success(&run);
    String::from_utf8_lossy(&run.stdout).into_owned()
}

/// The lines of report `file` of `dir` that start with one of `kinds`, sorted.
fn records(dir: &Path, file: &str, kinds: &[&str]) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join(file)).expect("a report");
    let of_kinds = |l: &&str| kinds.contains(&l.split('\t').next().unwrap_or(""));
    let mut lines: Vec<String> = text.lines().filter(of_kinds).map(str::to_owned).collect();
    lines.sort();
    lines
}

/// Puts the files of directory `lib` of `dir` into `dir`/lib.jar.
fn pack_lib(dir: &Path) {
    let files = ["Lib$.nir", "Lib.nir", "Lib.tasty"].map(|f| format!("lib/{f}"));
    let bytes = files.each_ref().map(|f| std::fs::read(dir.join("lib").join(f)).expect("a library file"));
    let entries: Vec<(String, &[u8])> = files.into_iter().zip(bytes.iter().map(Vec::as_slice)).collect();
    jvmgen::jar::write(&dir.join("lib.jar"), &entries, None).expect("writing lib.jar");
}

/// A chain of macros compiles in three runs into one output with one report, which names every
/// file, the dependencies between the sources and no file of the earlier runs; their directory is
/// removed.
#[test]
fn a_chain_of_macros_compiles_into_one_output_with_one_report() {
    let dir = sources("chain", &[&[("Lib.scala", COUNTING_LIB)], &CHAIN[..]].concat());
    assert_success(&aot(&dir, &["-d", "lib", "Lib.scala"]));
    let options = ["--zinc-api", "--report", "report.tsv", "--cp", "lib", "-d", "out"];
    assert_success(&aot(&dir, &[&options[..], &CHAIN.map(|(file, _)| file)].concat()));

    let text = std::fs::read_to_string(dir.join("report.tsv")).expect("a report");
    assert!(!text.contains("earlier"), "{text}");
    let classes = records(&dir, "report.tsv", &["class"]);
    for (class, source) in [("A", "A.scala"), ("B", "B.scala"), ("Main", "Main.scala")] {
        for file in [format!("{class}$.nir"), format!("{class}.nir"), format!("{class}.tasty")] {
            assert!(dir.join("out/app").join(&file).is_file(), "{file} missing");
            let record = format!("class\tapp/{file}\t{source}");
            let written = classes.iter().filter(|r| r.starts_with(&record)).count();
            assert_eq!(written, 1, "{record}: {classes:?}");
        }
    }
    assert_eq!(records(&dir, "report.tsv", &["main"]), ["main\tapp.Main\tMain.scala"]);
    for dep in ["app.B\tDependencyByMemberRef\tapp.A", "app.Main\tDependencyByMemberRef\tapp.B"] {
        assert!(records(&dir, "report.tsv", &["dep"]).contains(&format!("dep\t{dep}")), "{text}");
    }
    let names =
        std::fs::read_dir(&dir).expect("the test directory").map(|e| e.expect("an entry").file_name());
    let left: Vec<_> = names.filter(|n| n.to_string_lossy().contains("earlier")).collect();
    assert!(left.is_empty(), "an earlier run's files left behind: {left:?}");
}

/// The third run starts the class path's macros again, as dotty's new macro class loader does,
/// also those of a jar, whose NIR the library image holds: `Lib.one` counts from 1 in `Main`.
#[test]
fn third_runs_start_the_class_path_again() {
    let dir = sources("third", &[&[("Lib.scala", COUNTING_LIB)], &CHAIN[..]].concat());
    assert_success(&aot(&dir, &["-d", "lib", "Lib.scala"]));
    pack_lib(&dir);
    for (lib, out) in [("lib", "from-dir"), ("lib.jar", "from-jar")] {
        let args = ["--cp", lib, "-d", out, "A.scala", "B.scala", "Main.scala"];
        assert_success(&aot(&dir, &args));
        assert_eq!(output_of(&dir, &[out, lib], "app.Main"), "(1,20,10,1)\n", "{lib}");
    }
}

/// The macro of the run expands, not the one an earlier compile left in the output directory on
/// the class path.
#[test]
fn macros_of_the_run_come_before_those_of_the_class_path() {
    let mac = |n: i32| {
        format!(
            "import scala.quoted.*\nobject M {{ inline def n: Int = ${{ impl }}; \
             def impl(using Quotes): Expr[Int] = Expr({n}) }}\n"
        )
    };
    let dir = sources("stale", &[("M.scala", &mac(1))]);
    assert_success(&aot(&dir, &["-d", "out", "M.scala"]));
    std::fs::write(dir.join("M.scala"), mac(2)).expect("M.scala");
    std::fs::write(dir.join("U.scala"), "object U { def main(args: Array[String]): Unit = println(M.n) }\n")
        .expect("U.scala");
    assert_success(&aot(&dir, &["--cp", "out", "-d", "out", "M.scala", "U.scala"]));
    assert_eq!(output_of(&dir, &["out"], "U"), "2\n");
}

/// Macros read a resource of a class path entry in the first run and another one in the second,
/// which has the directory of the first run before that entry.
#[test]
fn macros_of_later_runs_read_the_resources_of_the_class_path() {
    let lib = "import scala.quoted.*
object Res:
  inline def read(inline name: String): String = ${ readImpl('name) }
  def readImpl(name: Expr[String])(using Quotes): Expr[String] = Expr(load(name.valueOrAbort))
  def load(name: String): String =
    scala.io.Source.fromInputStream(getClass.getResourceAsStream(name)).mkString
";
    let mac = "import scala.quoted.*
object M:
  val a = Res.read(\"/a.txt\")
  inline def b: String = ${ impl }
  def impl(using Quotes): Expr[String] = Expr(Res.load(\"/b.txt\"))
";
    let code = "object U { def main(args: Array[String]): Unit = println(M.a + M.b) }\n";
    let dir = sources("resources", &[("Res.scala", lib), ("M.scala", mac), ("U.scala", code)]);
    assert_success(&aot(&dir, &["-d", "lib", "Res.scala"]));
    for (file, text) in [("a.txt", "first "), ("b.txt", "second")] {
        std::fs::write(dir.join("lib").join(file), text).expect("a resource");
    }
    assert_success(&aot(&dir, &["--cp", "lib", "-d", "out", "M.scala", "U.scala"]));
    assert_eq!(output_of(&dir, &["out", "lib"], "U"), "first second\n");
}

/// An executable of several files reports the type error of one of them, not that the other needs
/// the file refused.
#[test]
fn executables_report_the_refused_file_only() {
    let code = "object User { def main(args: Array[String]): Unit = println(Wrong.n) }\n";
    let wrong = "object Wrong { val n = 1; val s: String = 2 }\n";
    let dir = sources("wrong", &[("Wrong.scala", wrong), ("User.scala", code)]);
    let run = aot(&dir, &["-o", "main.bin", "Wrong.scala", "User.scala"]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("Wrong.scala:1:") && !stderr.contains("User.scala"), "{stderr}");
}

/// A file that needs a class of a file calling a macro of the run compiles with it into an
/// executable.
#[test]
fn executables_hold_files_that_need_suspended_ones() {
    let mac = "import scala.quoted.*\nobject M { inline def n: Int = ${ impl }; \
               def impl(using Quotes): Expr[Int] = Expr(5) }\n";
    let middle = "object Middle { val n = M.n; class Box(val m: Int) }\n";
    let code = "object U { def main(args: Array[String]): Unit = println(Middle.Box(Middle.n).m) }\n";
    let dir = sources("needing", &[("M.scala", mac), ("Middle.scala", middle), ("U.scala", code)]);
    assert_success(&aot(&dir, &["-o", "main.bin", "M.scala", "Middle.scala", "U.scala"]));
    let run = Command::new(dir.join("main.bin")).output().expect("running the executable");
    assert_eq!(String::from_utf8_lossy(&run.stdout), "5\n");
}

/// A macro whose implementation makes an object of a class that the run compiles later suspends the
/// file that calls it until then, also where that class is in a file suspended for a transparent
/// macro of the run, as with dotty (#1140).
#[test]
fn macros_that_need_a_class_of_the_run_suspend_their_callers() {
    let mac = "import scala.quoted.*
object Mac:
  transparent inline def name: Any = ${ nameImpl }
  def nameImpl(using Quotes): Expr[Any] = Expr(\"big\")
";
    let big = |member: &str| {
        format!(
            "import scala.util.FromDigits
import scala.quoted.*
case class Big(s: String)
object Big:
  {member}
  given FromDigits[Big]:
    override inline def fromDigits(digits: String): Big = ${{ BigImpl('digits) }}
"
        )
    };
    let implementation = "import scala.quoted.*
object BigImpl:
  def apply(digits: Expr[String])(using Quotes): Expr[Big] =
    digits.value match
      case Some(s) =>
        val Big(t) = Big(s + \"!\")
        '{ Big(${ Expr(t) }) }
      case None => '{ Big($digits) }
";
    let code = "import scala.language.experimental.genericNumberLiterals
object Use:
  def main(args: Array[String]): Unit =
    val x: Big = 1234
    println(x)
";
    for (name, member) in [("missing-class", ""), ("missing-class-transparent", "val tag = Mac.name")] {
        let big = big(member);
        let files =
            [("Mac.scala", mac), ("Big.scala", &big), ("BigImpl.scala", implementation), ("Use.scala", code)];
        let dir = sources(name, &files);
        let args = ["-d", "out", "Mac.scala", "Big.scala", "BigImpl.scala", "Use.scala"];
        assert_success(&aot(&dir, &args));
        assert_eq!(output_of(&dir, &["out"], "Use"), "Big(1234!)\n", "{name}");
    }
}

/// The new version of a macro expands although a macro of the class path has run the old one, and
/// that macro runs the new one too (#1151).
#[test]
fn a_recompiled_macro_replaces_the_version_a_macro_has_run() {
    let mac = |n: i32| {
        format!(
            "import scala.quoted.*\nobject M {{ inline def v: Int = ${{ impl }}; \
             def impl(using Quotes): Expr[Int] = Expr({n}); def helper: Int = {n} }}\n"
        )
    };
    let calling = "import scala.quoted.*\nobject H { inline def v: Int = ${ impl }; \
                   def impl(using Quotes): Expr[Int] = Expr(M.helper + 200) }\n";
    let code = "object U { def main(args: Array[String]): Unit = println((H.v, M.v)) }\n";
    let dir = sources("recompiled", &[("M.scala", &mac(2)), ("H.scala", calling), ("U.scala", code)]);
    std::fs::create_dir_all(dir.join("out")).expect("an output directory");
    let compile =
        |files: &[&str]| assert_success(&aot(&dir, &[&["--cp", "out", "-d", "out"], files].concat()));
    compile(&["M.scala", "H.scala", "U.scala"]);
    std::fs::write(dir.join("M.scala"), mac(3)).expect("a source file");
    compile(&["M.scala", "U.scala"]);
    assert_eq!(output_of(&dir, &["out"], "U"), "(203,3)\n");
}

/// Defines macro `Lib.v`, which gives `n`, and method `Lib.helper`, also `n`; `first` comes before.
fn recompiled_lib(n: i32, first: &str) -> String {
    format!(
        "import scala.quoted.*\nobject Lib {{ {first} inline def v: Int = ${{ impl }}; \
         def impl(using Quotes): Expr[Int] = Expr({n}); def helper: Int = {n} }}\n"
    )
}

/// Defines a macro whose implementation runs `Lib.helper`.
const CALLS_LIB: &str = "import scala.quoted.*\nobject H { inline def v: Int = ${ impl }; \
                         def impl(using Quotes): Expr[Int] = Expr(Lib.helper + 200) }\n";

/// Calls the macros of `CALLS_LIB` and `recompiled_lib`.
const CALLS_BOTH: &str = "object U { def main(args: Array[String]): Unit = println((H.v, Lib.v)) }\n";

/// The new version of a macro that only the second run compiles expands in the third, although the
/// VM has loaded the old one in the first (#1151).
#[test]
fn a_macro_recompiled_in_the_second_run_replaces_its_old_version() {
    let first = "import scala.quoted.*\nobject First { inline def v: Int = ${ impl }; \
                 def impl(using Quotes): Expr[Int] = Expr(1) }\n";
    let lib = |n| recompiled_lib(n, "val w = First.v;");
    let files =
        [("First.scala", first), ("Lib.scala", &lib(2)), ("H.scala", CALLS_LIB), ("U.scala", CALLS_BOTH)];
    let dir = sources("recompiled-second", &files);
    std::fs::create_dir_all(dir.join("out")).expect("an output directory");
    let compile =
        |files: &[&str]| assert_success(&aot(&dir, &[&["--cp", "out", "-d", "out"], files].concat()));
    compile(&["First.scala", "Lib.scala"]);
    compile(&["H.scala"]);
    std::fs::write(dir.join("Lib.scala"), lib(3)).expect("a source file");
    compile(&["First.scala", "Lib.scala", "U.scala"]);
    assert_eq!(output_of(&dir, &["out"], "U"), "(203,3)\n");
}

/// The new version of a macro expands although the VM has loaded the old one from a jar (#1151).
#[test]
fn a_recompiled_macro_replaces_the_version_of_a_jar() {
    let lib = |n| format!("package lib\n{}", recompiled_lib(n, ""));
    let [calls_lib, calls_both] = [CALLS_LIB, CALLS_BOTH].map(|text| format!("import lib.Lib\n{text}"));
    let files = [("Lib.scala", &*lib(2)), ("H.scala", &calls_lib), ("U.scala", &calls_both)];
    let dir = sources("recompiled-jar", &files);
    assert_success(&aot(&dir, &["-d", "lib", "Lib.scala"]));
    pack_lib(&dir);
    assert_success(&aot(&dir, &["--cp", "lib.jar", "-d", "h", "H.scala"]));
    std::fs::write(dir.join("Lib.scala"), lib(3)).expect("a source file");
    assert_success(&aot(&dir, &["--cp", "lib.jar", "--cp", "h", "-d", "out", "Lib.scala", "U.scala"]));
    assert_eq!(output_of(&dir, &["out", "h"], "U"), "(203,3)\n");
}

/// A macro called in the file that defines it is refused beside other files and alone, with `-d`
/// and `-o`, as dotty rejects it ("Cannot call macro method impl defined in the same source
/// file").
#[test]
fn macros_called_in_their_own_file_are_refused() {
    let own = "import scala.quoted.*
object Own { inline def n: Int = ${ impl }; def impl(using Quotes): Expr[Int] = Expr(3) }
object Self { def main(args: Array[String]): Unit = println(Own.n) }
";
    let dir = sources("self", &[("Self.scala", own), ("Other.scala", "object Other\n")]);
    for files in [&["Self.scala"][..], &["Self.scala", "Other.scala"]] {
        for to in [["-d", "out"], ["-o", "main.bin"]] {
            let run = aot(&dir, &[&to[..], files].concat());
            assert!(!run.status.success(), "{to:?} {files:?}");
            let stderr = String::from_utf8_lossy(&run.stderr);
            assert!(stderr.contains("a macro implementation defined in the same run"), "{stderr}");
            assert!(stderr.contains("Self.scala:3:"), "{stderr}");
            assert!(!dir.join(to[1]).exists(), "{to:?} {files:?} writes its output");
        }
    }
}

/// Inline methods with quotes, one with a quote in a splice.
const INLINED_QUOTES: &str = "object M {
  transparent inline def direct(inline x: Any)(using q: Quotes): String =
    Type.show[List[Int]]
  inline def nested(using Quotes): String =
    '{ List(${ val one = '{ 1 }; one }) }.show
  inline def where(using q: Quotes): String =
    import q.reflect.*
    val p = '{ 1 }.asTerm.pos
    s\"${p.sourceFile.name}:${p.startLine}:${p.startColumn}\"
}
";

/// Macros whose implementations call the methods of [`INLINED_QUOTES`].
const QUOTE_IMPLS: &str = "import scala.quoted.*
object N {
  def impl(using Quotes): Expr[String] = Expr(M.direct(0))
  inline def name: String = ${ impl }
  def nestedImpl(using Quotes): Expr[String] = Expr(M.nested)
  inline def nested: String = ${ nestedImpl }
  def whereImpl(using Quotes): Expr[String] = Expr(M.where)
  inline def where: String = ${ whereImpl }
}
";

/// The methods of [`INLINED_QUOTES`], in a file longer than [`QUOTE_IMPLS`], and the macros
/// calling them, in one run: the implementations, lowered from their TASTy for the macro VM, keep
/// the quotes in the inline methods' source, and the executable prints dotty's output (#1305).
#[test]
fn quotes_inlined_from_another_file_of_the_run_keep_their_source() {
    let pad =
        "// xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
    let m = format!("import scala.quoted.*\n{}{INLINED_QUOTES}", pad.repeat(4));
    let call = "object V { def main(args: Array[String]): Unit = println((N.name, N.nested, N.where)) }\n";
    let dir = sources("inlined-quotes", &[("M.scala", &m), ("U.scala", QUOTE_IMPLS), ("V.scala", call)]);
    assert_success(&aot(&dir, &["-o", "main.bin", "M.scala", "U.scala", "V.scala"]));
    let run = Command::new(dir.join("main.bin")).output().expect("running the executable");
    let expected =
        "(scala.collection.immutable.List[scala.Int],scala.List.apply[scala.Int](1),V.scala:0:76)\n";
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{}", String::from_utf8_lossy(&run.stderr));
}

/// The macro VM and an executable run quotes whose local classes call a member of the outer
/// class's parent (#1352) and have methods bounded by the spliced type (#1332).
#[test]
fn local_classes_of_quotes_call_parents_and_members_of_the_spliced_type() {
    let mac = r#"import scala.quoted.*
class Base { def f(x: Int): String = "Base" }
object Mac:
  inline def outer: String = ${ outerImpl }
  def outerImpl(using Quotes): Expr[String] =
    '{
      class C extends Base {
        class In { def g: String = C.super.f(2) }
        override def f(x: Int): String = "C"
      }
      val c = new C
      new c.In().g
    }
  inline def bounded[V](v: V): String = ${ boundedImpl[V]('v) }
  def boundedImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f[T <: V](a: T): String = "T" }
      class Of[A <: V] { def g(a: A): String = "A" }
      new Box().f($v) + new Of[V]().g($v)
    }
"#;
    let again = r#"import scala.quoted.*
object Again:
  inline def run: String = ${ runImpl }
  def runImpl(using Quotes): Expr[String] = Expr(Mac.outer + Mac.bounded(1))
"#;
    let code = r#"object Main:
  def main(args: Array[String]): Unit =
    println(List(Mac.outer, Mac.bounded("s"), Mac.bounded(1), Again.run))
"#;
    let files = [("Mac.scala", mac), ("Again.scala", again), ("Main.scala", code)];
    let dir = sources("quoted-local-classes", &files);
    assert_success(&aot(&dir, &["-d", "out", "Mac.scala", "Again.scala", "Main.scala"]));
    assert_eq!(output_of(&dir, &["out"], "Main"), "List(Base, TA, TA, BaseTA)\n");
}
