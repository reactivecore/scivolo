//! Macros defined and called in one run: the calling files compiled after the others, as dotty
//! suspends them. dotty's TASTy and module class files beside the sources come from one dotty run
//! from the repository root:
//! `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD -d out tests/jvm/samerunmacro/*.scala`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The files of the program, from the repository root.
const FILES: [&str; 3] = [
    "tests/jvm/samerunmacro/Mac.scala",
    "tests/jvm/samerunmacro/Use.scala",
    "tests/jvm/samerunmacro/Later.scala",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Lists the files and directories beside output `out` whose names start with its name and
/// `.earlier`, sorted.
fn earlier_dirs(out: &Path) -> Vec<PathBuf> {
    let prefix = format!("{}.earlier", out.file_name().expect("a name").to_str().expect("a name"));
    let beside = std::fs::read_dir(out.parent().expect("a parent")).expect("the parent directory");
    let paths = beside.map(|e| e.expect("an entry").path());
    let mut found: Vec<PathBuf> = paths
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix)))
        .collect();
    found.sort();
    found
}

/// Makes directory `dir` of an earlier run with a TASTy file.
fn earlier_run(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("mr")).expect("an earlier run's directory");
    std::fs::write(dir.join("mr/Later.tasty"), b"other").expect("an earlier run's TASTy file");
}

/// Makes lock file `lock`, locked if `held`.
fn lock_file(lock: &Path, held: bool) -> std::fs::File {
    let file = std::fs::File::create(lock).expect("a lock file");
    if held {
        file.lock().expect("locking");
    }
    file
}

/// Runs scivolo-jvm from the repository root on `files` into `out`.
fn compile(out: &Path, files: &[&str]) -> Output {
    compile_with(&[], out, files)
}

/// Runs scivolo-jvm from the repository root with options `args` on `files` into `out`.
fn compile_with(args: &[&str], out: &Path, files: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(root()).args(args).arg("-d").arg(out).args(files);
    run.output().expect("running scivolo-jvm")
}

/// The `api` and `name` records of classes `Use` and `Later` in the `--zinc-api` report of
/// compiling `files` into `dir`/out with options `args`, and the report's text.
fn api_records(dir: &Path, args: &[&str], files: &[&str]) -> (Vec<String>, String) {
    std::fs::create_dir_all(dir).expect("a test directory");
    let report = dir.join("report.tsv");
    let mut options = vec!["--no-javac", "--zinc-api", "--report", report.to_str().expect("a path")];
    options.extend(args);
    let run = compile_with(&options, &dir.join("out"), files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(&report).expect("a report");
    let mut records = Vec::new();
    let mut of_caller = false;
    for l in text.lines() {
        if l.starts_with("api\t") {
            of_caller = ["mr.Use", "mr.Later"].iter().any(|c| l.split('\t').nth(2) == Some(c));
        }
        if of_caller && (l.starts_with("api\t") || l.starts_with("name\t")) {
            records.push(l.to_owned());
        }
    }
    (records, text)
}

/// Under `--zinc-api` the callers compile after Mac.scala as without it, with the API records of
/// a compilation against Mac.scala's classes on the class path, and no record names the classes
/// of the earlier run.
#[test]
fn macros_called_in_their_run_expand_under_zinc_api_with_one_report() {
    let dir = root().join("tmp/jvm-test/samerunmacro-zinc");
    let _ = std::fs::remove_dir_all(&dir);
    let (same_run, text) = api_records(&dir.join("same-run"), &[], &FILES);
    assert!(!text.contains(".earlier"), "{text}");
    let left = earlier_dirs(&dir.join("same-run/out"));
    assert!(left.is_empty(), "the earlier run's classes left behind: {left:?}");
    let lib = dir.join("lib");
    let run = compile_with(&["--no-javac"], &lib, &FILES[..1]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (separate, _) =
        api_records(&dir.join("separate"), &["--cp", lib.to_str().expect("a path")], &FILES[1..]);
    assert!(same_run.len() > 2, "{same_run:?}");
    assert_eq!(same_run, separate);
}

/// A macro of Mac.scala called from Use.scala and from Later.scala, which Use.scala also calls:
/// both callers compile after Mac.scala, write dotty's TASTy and module classes, whose line
/// numbers give the expansion the line of the call's file at the splice's offset in Mac.scala
/// (#382), and run. The directories of earlier runs of other compiles into the same output, as
/// parallel compiles have, are not read; one whose lock file its compile holds stays, one whose
/// lock file nobody holds is removed with it, as is this compile's.
#[test]
fn macros_called_in_their_run_expand_after_their_file_compiles() {
    let out = root().join("tmp/jvm-test/samerunmacro");
    let _ = std::fs::remove_dir_all(&out);
    let shared = out.with_extension("earlier");
    let other = out.with_extension("earlier-1");
    for dir in [&shared, &other, &out.with_extension("earlier-2")] {
        earlier_run(dir);
    }
    let held = lock_file(&out.with_extension("earlier-1.lock"), true);
    drop(lock_file(&out.with_extension("earlier-2.lock"), false));
    let run = compile(&out, &FILES);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let left = [shared.clone(), other.clone(), out.with_extension("earlier-1.lock")];
    assert_eq!(earlier_dirs(&out), left, "an earlier run's directory removed or left behind");
    assert!(other.join("mr/Later.tasty").exists(), "{other:?} emptied");
    drop(held);
    for dir in [shared, other] {
        std::fs::remove_dir_all(dir).expect("removing another compile's directory");
    }
    std::fs::remove_file(&left[2]).expect("removing the other compile's lock file");
    for class in ["Use", "Later"] {
        let ours = std::fs::read(out.join(format!("mr/{class}.tasty"))).expect("our TASTy");
        let dotty = root().join(format!("tests/jvm/samerunmacro/dotty-{class}.tasty"));
        assert!(ours == std::fs::read(dotty).expect("dotty's TASTy"), "{class}.tasty differs from dotty's");
        let ours = std::fs::read(out.join(format!("mr/{class}$.class"))).expect("our module class");
        let dotty = root().join(format!("tests/jvm/samerunmacro/dotty-{class}-module.class"));
        assert!(ours == std::fs::read(dotty).expect("dotty's class"), "{class}$.class differs from dotty's");
    }
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run =
        Command::new("java").args(["-Xverify:all", "-cp", &classpath, "mr.Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "HI\nAA\n");
}

/// A compile of several runs into the working directory (`-d .`) keeps the files in it and leaves
/// no directory of earlier runs.
#[test]
fn several_runs_into_the_working_directory_keep_its_files() {
    let dir = root().join("tmp/jvm-test/samerunmacro-dot");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*\nobject M { inline def two: Int = ${ impl }; \
               def impl(using Quotes): Expr[Int] = Expr(2) }\n";
    std::fs::write(dir.join("M.scala"), mac).expect("M.scala");
    std::fs::write(dir.join("U.scala"), "object U { val two = M.two }\n").expect("U.scala");

    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let run = run.current_dir(&dir).args(["-d", ".", "M.scala", "U.scala"]).output();
    let run = run.expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let entries = std::fs::read_dir(&dir).expect("the test directory").map(|e| e.expect("an entry"));
    let mut names: Vec<String> =
        entries.map(|e| e.file_name().into_string().expect("a UTF-8 name")).collect();
    names.sort();
    let classes = ["M$.class", "M.class", "M.scala", "M.tasty", "U$.class", "U.class", "U.scala", "U.tasty"];
    assert_eq!(names, classes);
}

/// A macro called in the file that defines it is refused, as dotty rejects it ("Cannot call macro
/// method shoutImpl defined in the same source file").
#[test]
fn macros_called_in_their_own_file_are_refused() {
    let dir = root().join("tmp/jvm-test/samerunmacro-self");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let text = std::fs::read_to_string(root().join(FILES[0])).expect("Mac.scala");
    let source = dir.join("Self.scala");
    std::fs::write(&source, format!("{text}\nobject Self:\n  val x = Mac.shout(\"hi\")\n"))
        .expect("Self.scala");
    let run = compile(&dir.join("out"), &[source.to_str().expect("a path")]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("a macro implementation defined in the same run"), "{stderr}");
}

/// The members of a file with macros are checked against those they override, and its classes for
/// members left out, also where the macros suspend another file of the run (#1342).
#[test]
fn overrides_of_the_files_left_are_checked_where_a_file_is_suspended() {
    let dir = root().join("tmp/jvm-test/samerunmacro-overrides");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*\nclass F { final def f = 1 }\ntrait A { def a: Int }\n\
               object M { class G extends F { override def f = 2 }; class B extends A;\n\
               inline def two: Int = ${ impl }; def impl(using Quotes): Expr[Int] = Expr(2) }\n";
    let (m, u) = (dir.join("M.scala"), dir.join("U.scala"));
    std::fs::write(&m, mac).expect("M.scala");
    std::fs::write(&u, "object U { val two = M.two }\n").expect("U.scala");
    let run = compile(&dir.join("out"), &[m.to_str().expect("a path"), u.to_str().expect("a path")]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("cannot override final member method f"), "{stderr}");
    assert!(stderr.contains("class B needs to be abstract"), "{stderr}");
}

/// A macro annotation of the run on a definition suspends its file, as with dotty (#1140).
#[test]
fn macro_annotations_of_the_run_suspend_the_files_that_have_them() {
    let dir = root().join("tmp/jvm-test/samerunmacro-annotation");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.annotation.{experimental, MacroAnnotation}
import scala.quoted.*
@experimental class twice extends MacroAnnotation:
  def transform(using Quotes)(d: quotes.reflect.Definition, c: Option[quotes.reflect.Definition]) =
    import quotes.reflect.*
    d match
      case DefDef(name, params, tpt, Some(rhs)) =>
        given Quotes = d.symbol.asQuotes
        List(DefDef.copy(d)(name, params, tpt, Some('{ ${ rhs.asExprOf[Int] } * 2 }.asTerm)))
      case _ => List(d)
";
    let code = "import scala.annotation.experimental
@experimental object Use:
  @twice def f: Int = 21
  def main(args: Array[String]): Unit = println(f)
";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let files = [use_file.to_str().expect("a path"), mac_file.to_str().expect("a path")];
    let run = compile(&dir.join("out"), &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "42\n");
    }
}

/// `Select.overloaded` in a macro annotation chooses as in another macro (#1476).
#[test]
fn macro_annotations_call_overloaded_methods() {
    let annotation = "import scala.annotation.{experimental, MacroAnnotation}
import scala.quoted.*
object O:
  def f(a: Long): String = s\"L$a\"
  def f(a: String): String = a
  def f(a: Int, xs: Int*): String = s\"$a $xs\"
@experimental class calls extends MacroAnnotation:
  def transform(using Quotes)(d: quotes.reflect.Definition, c: Option[quotes.reflect.Definition]) =
    import quotes.reflect.*
    def call(args: Int*) =
      val terms = args.toList.map(i => Literal(IntConstant(i)))
      Select.overloaded('{ O }.asTerm, \"f\", Nil, terms).asExprOf[String]
    d match
      case DefDef(name, params, tpt, Some(_)) =>
        List(DefDef.copy(d)(name, params, tpt, Some('{ ${ call(1, 2, 3) } + ${ call(4, 5) } }.asTerm)))
      case _ => List(d)
";
    let code = "import scala.annotation.experimental
@experimental object Use:
  @calls def f: String = \"\"
  def main(args: Array[String]): Unit = println(f)
";
    let sources = [("Ann.scala", annotation), ("Use.scala", code)];
    compiles_and_prints("samerunmacro-annotation-overload", &sources, "1 ArraySeq(2, 3)4 ArraySeq(5)\n");
}

/// An argument of `Select.overloaded` in a macro annotation that does not conform to its parameter is
/// refused, as dotty refuses it: a quoted function for a `Runnable`.
#[test]
fn macro_annotations_check_the_arguments_of_overloaded_methods() {
    let annotation = "import scala.annotation.{experimental, MacroAnnotation}
import scala.quoted.*
object O:
  def f(r: Runnable): String = { r.run(); \"ran\" }
  def f(a: String): String = a
@experimental class calls extends MacroAnnotation:
  def transform(using Quotes)(d: quotes.reflect.Definition, c: Option[quotes.reflect.Definition]) =
    import quotes.reflect.*
    def call = Select.overloaded('{ O }.asTerm, \"f\", Nil, List('{ () => print(1) }.asTerm))
    d match
      case DefDef(name, params, tpt, Some(_)) => List(DefDef.copy(d)(name, params, tpt, Some(call)))
      case _ => List(d)
";
    let code = "import scala.annotation.experimental
@experimental object Use:
  @calls def f: String = \"\"
";
    let sources = [("Ann.scala", annotation), ("Use.scala", code)];

    let (_, run) = compile_sources("samerunmacro-annotation-mismatch", &sources);

    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && errors.contains("does not conform to its parameter"), "{errors}");
}

/// Big.scala of the `Big` literals with member `member` in object `Big`.
fn big(member: &str) -> String {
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
}

/// The macro implementation of the `Big` literals, which makes a `Big` while it runs.
const BIG_IMPL: &str = "import scala.quoted.*
object BigImpl:
  def apply(digits: Expr[String])(using Quotes): Expr[Big] =
    digits.value match
      case Some(s) =>
        val Big(t) = Big(s + \"!\")
        '{ Big(${ Expr(t) }) }
      case None => '{ Big($digits) }
";

/// A `Big` literal, printed.
const BIG_USE: &str = "import scala.language.experimental.genericNumberLiterals
object Use:
  def main(args: Array[String]): Unit =
    val x: Big = 1234
    println(x)
";

/// A transparent macro of the run.
const TRANSPARENT_MAC: &str = "import scala.quoted.*
object Mac:
  transparent inline def name: Any = ${ nameImpl }
  def nameImpl(using Quotes): Expr[Any] = Expr(\"big\")
";

/// Compiles `sources` into tmp/jvm-test/`name`, without directories of earlier runs left, and
/// runs `Use`, which prints `expected`.
fn compiles_and_prints(name: &str, sources: &[(&str, &str)], expected: &str) {
    let (dir, run) = compile_sources(name, sources);
    assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
    let left = earlier_dirs(&dir.join("out"));
    assert!(left.is_empty(), "{name}: the earlier runs' files left behind: {left:?}");
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, expected, "{name}");
    }
}

/// A macro whose implementation makes an object of a class that the run compiles later: the
/// lowering of the implementation reads the classes of the suspended files from their outlines,
/// the macro VM misses their code, and the calling files suspend until it is compiled, as with
/// dotty (#1140).
#[test]
fn macros_that_need_a_class_of_the_run_suspend_their_callers() {
    let sources = [("Big.scala", big("")), ("BigImpl.scala", BIG_IMPL.into()), ("Use.scala", BIG_USE.into())];
    let sources: Vec<(&str, &str)> = sources.iter().map(|(f, t)| (*f, t.as_str())).collect();
    compiles_and_prints("samerunmacro-missing-class", &sources, "Big(1234!)\n");
}

/// The class `Big` that a macro implementation makes is in a file suspended for a transparent
/// macro of the run, directly or as it reads a member that macro types: the callers wait for it,
/// the macro VM reads the expansion's call trace in its TASTy, and the program prints dotty's
/// output (#1140).
#[test]
fn classes_of_files_suspended_in_transparent_calls_suspend_their_callers() {
    let tag = ("Tag.scala", "object Tag:\n  val tag = Mac.name\n");
    let variants = [
        ("samerunmacro-transparent", big("val tag = Mac.name"), None),
        ("samerunmacro-reader", big("def label = Tag.tag"), Some(tag)),
    ];
    for (name, big, more) in &variants {
        let mut sources =
            vec![("Mac.scala", TRANSPARENT_MAC), ("Big.scala", big), ("BigImpl.scala", BIG_IMPL)];
        sources.extend(more.iter().copied().chain([("Use.scala", BIG_USE)]));
        compiles_and_prints(name, &sources, "Big(1234!)\n");
    }
}

/// A macro implementation that only quotes a class of a file suspended for a transparent macro
/// compiles, and a macro annotation that makes an object of such a class expands once it is
/// compiled, as with dotty (#1140).
#[test]
fn classes_of_files_suspended_in_transparent_calls_serve_quotes_and_annotations() {
    let quoting = "import scala.quoted.*
object BigImpl:
  def apply(digits: Expr[String])(using Quotes): Expr[Big] = '{ Big($digits + \"?\") }
";
    let big = big("val tag = Mac.name");
    let sources = [
        ("Mac.scala", TRANSPARENT_MAC),
        ("Big.scala", &big),
        ("BigImpl.scala", quoting),
        ("Use.scala", BIG_USE),
    ];
    compiles_and_prints("samerunmacro-quoting", &sources, "Big(1234?)\n");

    let annotation = "import scala.annotation.{experimental, MacroAnnotation}
import scala.quoted.*
@experimental class bump extends MacroAnnotation:
  def transform(using Quotes)(d: quotes.reflect.Definition, c: Option[quotes.reflect.Definition]) =
    import quotes.reflect.*
    val n = Box(41).n + 1
    d match
      case DefDef(name, params, tpt, Some(_)) => List(DefDef.copy(d)(name, params, tpt, Some(Literal(IntConstant(n)))))
      case _ => List(d)
";
    let boxed = "case class Box(n: Int)\nobject Box:\n  val tag = Mac.name\n";
    let code = "import scala.annotation.experimental
@experimental object Use:
  @bump def f: Int = 0
  def main(args: Array[String]): Unit = println(f)
";
    let sources = [
        ("Mac.scala", TRANSPARENT_MAC),
        ("Ann.scala", annotation),
        ("Box.scala", boxed),
        ("Use.scala", code),
    ];
    compiles_and_prints("samerunmacro-annotation-class", &sources, "42\n");
}

/// Writes `sources` into tmp/jvm-test/`name` and compiles them into its `out`; the directory and
/// the compile's output.
fn compile_sources(name: &str, sources: &[(&str, &str)]) -> (PathBuf, Output) {
    let dir = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mut files = Vec::new();
    for (file, text) in sources {
        std::fs::write(dir.join(file), text).expect("a source");
        files.push(dir.join(file).to_str().expect("a path").to_owned());
    }
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let run = compile(&dir.join("out"), &files);
    (dir, run)
}

/// A file suspended while typed for a transparent macro of the run, whose result type decides
/// the overload an inline method of the file selects, gets no outline, and the file of a macro
/// implementation that calls that inline method waits for it (#1268): the macro runs against the
/// final declarations. dotty stops with cyclic macro dependencies in Use.scala.
#[test]
fn files_suspended_in_transparent_calls_declare_no_classes_to_macros() {
    let sources = [
        (
            "Mac.scala",
            "import scala.quoted.*
object Mac:
  transparent inline def name: Any = ${ nameImpl }
  def nameImpl(using Quotes): Expr[Any] = Expr(\"big\")
",
        ),
        (
            "Big.scala",
            "object Util:
  def f(x: Any): String = \"any\"
  def f(x: String): String = \"string\"
  def args: List[String] = Nil
object Big:
  def tag = Mac.name
  inline def which: String =
    val x = if Util.args.isEmpty then null else tag
    Util.f(x)
",
        ),
        (
            "Impl.scala",
            "import scala.quoted.*
object Impl:
  inline def make: String = ${ apply }
  def apply(using Quotes): Expr[String] = Expr(Big.which)
",
        ),
        (
            "Use.scala",
            "object Use:\n  def main(args: Array[String]): Unit =\n    println(Impl.make)\n    println(Big.which)\n",
        ),
    ];
    let (dir, run) = compile_sources("samerunmacro-retyped", &sources);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "string\nstring\n");
    }
}

/// The files that read a member whose inferred type a suspended transparent macro call gives, in a
/// term or only in a type, directly or through a member of such a file, suspend too and are typed
/// against its final type, as dotty suspends the unit that completes the member (#1268).
#[test]
fn files_reading_members_typed_by_suspended_macros_suspend() {
    let sources = [
        (
            "Mac.scala",
            "import scala.quoted.*
object Mac:
  transparent inline def name: Any = ${ nameImpl }
  def nameImpl(using Quotes): Expr[Any] = Expr(\"big\")
",
        ),
        ("Big.scala", "object Big:\n  def tag = Mac.name\n  val tagv = Mac.name\n  type T = tagv.type\n"),
        (
            "K.scala",
            "object K:
  def f(x: Any): String = \"any\"
  def f(x: String): String = \"string\"
  def get = f(Big.tag)
  def pass = Big.tag
",
        ),
        (
            "T.scala",
            "object T:
  def f(x: Any): String = \"t-any\"
  def f(x: String): String = \"t-string\"
  def get = f(null.asInstanceOf[Big.T])
",
        ),
        (
            "Use.scala",
            "object Use:
  def g(x: Any): String = \"g-any\"
  def g(x: String): String = \"g-string\"
  val v = Big.tagv
  def main(args: Array[String]): Unit =
    println(K.get)
    println(g(K.pass))
    println(g(v))
    println(T.get)
",
        ),
    ];
    let (dir, run) = compile_sources("samerunmacro-halftyped", &sources);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "string\ng-string\ng-string\nt-string\n");
    }
}

/// A macro of the run called in the code of `typeCheckErrors`, directly and through an inline
/// method, suspends the calling file, which lists the macro's error as dotty does (#1253).
#[test]
fn macros_of_the_run_in_type_check_errors_suspend_their_files() {
    let dir = root().join("tmp/jvm-test/samerunmacro-typecheckerrors");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*
object M {
  inline def fail(inline x: Any): Int = ${ failImpl('x) }
  def failImpl(x: Expr[Any])(using Quotes): Expr[Int] = quotes.reflect.report.errorAndAbort(\"no such thing\")
}
";
    let code = "import scala.compiletime.testing.typeCheckErrors
object Use {
  inline def errs(inline s: String) = typeCheckErrors(s).map(e => (e.message, e.lineContent, e.column))
  def main(args: Array[String]): Unit = {
    println(typeCheckErrors(\"M.fail(1)\").map(e => (e.message, e.lineContent, e.column)))
    println(errs(\"M.fail(1)\"))
  }
}
";
    let (mac_file, use_file) = (dir.join("M.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("M.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
    let run = compile(&dir.join("out"), &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        let direct = "List((no such thing,M.fail(1),6))\n";
        assert_eq!(out, format!("{direct}List((no such thing,    println(errs(\"M.fail(1)\")),16))\n"));
    }
}

/// A macro applying `def foo(x: Int)` to a `String` through `quotes.reflect` is an E007 at its
/// call, as dotty's retyping of the expansion reports it (`tests/neg/hidden-type-errors`).
#[test]
fn ill_typed_arguments_in_an_expansion_are_type_mismatches() {
    let dir = root().join("tmp/jvm-test/samerunmacro-illtyped");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*
object A:
  def foo(x: Int): Int = x
object X:
  inline def call(inline x: String): Any = ${ impl('x) }
  def impl(x: Expr[String])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    Apply(Select.unique('{A}.asTerm, \"foo\"), List(x.asTerm)).asExpr
";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, "object Use:\n  val x = X.call(\"s\")\n").expect("Use.scala");
    let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
    let run = compile(&dir.join("out"), &files);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("Use.scala:2:17: Found:    (\"s\" : String)\nRequired: Int"), "{stderr}");
}

/// A macro applying `def foo(x: Long)` to `Literal(IntConstant(1))` passes `1L`, and one passing
/// an opaque type's value where its quote in the opaque's scope sees the right-hand side
/// compiles, as in dotty.
#[test]
fn converted_constants_and_opaque_arguments_in_an_expansion_compile() {
    let dir = root().join("tmp/jvm-test/samerunmacro-conformed");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*
object A:
  def foo(x: Long): Long = x
  def bar(d: Double): Double = d
object X:
  inline def call: Long = ${ impl }
  def impl(using Quotes): Expr[Long] =
    import quotes.reflect.*
    Apply(Select.unique('{A}.asTerm, \"foo\"), List(Literal(IntConstant(1)))).asExprOf[Long]
object O:
  opaque type M = Double
  def apply(d: Double): M = d
  inline def show(inline m: M): Double = ${ showImpl('m) }
  def showImpl(m: Expr[M])(using Quotes): Expr[Double] = '{ A.bar($m) }
";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    let code = "object Use:\n  def main(args: Array[String]): Unit =\n    println(X.call)\n    println(O.show(O(2.0)))\n";
    std::fs::write(&use_file, code).expect("Use.scala");
    let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
    let out = dir.join("out");
    let run = compile(&out, &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "1\n2.0\n");
}

/// Macros applying methods whose parameter types name an earlier parameter, `(o: Dep, x: o.T)`,
/// check and convert the arguments against the type of the earlier argument, as in dotty (#1525).
#[test]
fn arguments_of_dependent_parameter_types_in_an_expansion_compile() {
    let mac = "import scala.quoted.*
trait Dep { type T; def mk: T }
object DInt extends Dep { type T = Int; def mk = 5 }
class DStr extends Dep { type T = String; def mk = \"str\" }
class DLong extends Dep { type T = Long; def mk = 7L }
object Ov {
  def dep(o: Dep, x: o.T): String = s\"dep $x\"
  def three(o: Dep, x: o.T, y: o.T): String = s\"three $x $y\"
  def repeated(o: Dep, xs: o.T*): String = xs.mkString(\"repeated \", \" \", \"\")
  def curried(o: Dep)(x: o.T, y: List[o.T]): String = s\"curried $x $y\"
}
object Mac {
  private def call(using Quotes)(name: String, args: quotes.reflect.Term*): Expr[String] = {
    import quotes.reflect.*
    Apply(Select.unique('{ Ov }.asTerm, name), args.toList).asExprOf[String]
  }
  inline def constant: String = ${ constantImpl }
  def constantImpl(using Quotes): Expr[String] = { import quotes.reflect.*; call(\"dep\", '{ DInt }.asTerm, '{ 3 }.asTerm) }
  inline def converted: String = ${ convertedImpl }
  def convertedImpl(using Quotes): Expr[String] = { import quotes.reflect.*; call(\"dep\", '{ new DLong }.asTerm, '{ 3 }.asTerm) }
  inline def several: String = ${ severalImpl }
  def severalImpl(using Quotes): Expr[String] = { import quotes.reflect.*; call(\"three\", '{ DInt }.asTerm, '{ 3 }.asTerm, '{ DInt.mk }.asTerm) }
  inline def vararg: String = ${ varargImpl }
  def varargImpl(using Quotes): Expr[String] = { import quotes.reflect.*; call(\"repeated\", '{ DInt }.asTerm, '{ 3 }.asTerm) }
  inline def path(d: Dep): String = ${ pathImpl('d) }
  def pathImpl(d: Expr[Dep])(using Quotes): Expr[String] = { import quotes.reflect.*; call(\"dep\", d.asTerm, Select.unique(d.asTerm, \"mk\")) }
  inline def clauses: String = ${ clausesImpl }
  def clausesImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val first = Apply(Select.unique('{ Ov }.asTerm, \"curried\"), List('{ DInt }.asTerm))
    Apply(first, List('{ 3 }.asTerm, '{ List(4) }.asTerm)).asExprOf[String]
  }
}
";
    let code = "object Use {
  def main(args: Array[String]): Unit = {
    val s = new DStr
    List(Mac.constant, Mac.converted, Mac.several, Mac.vararg, Mac.path(s), Mac.path(DInt), Mac.clauses).foreach(println)
  }
}
";
    let expected = "dep 3\ndep 3\nthree 3 5\nrepeated 3\ndep str\ndep 5\ncurried 3 List(4)\n";
    compiles_and_prints("samerunmacro-dependentargs", &[("Mac.scala", mac), ("Use.scala", code)], expected);
}

/// Macros applying generic or overloaded methods whose parameter types name an earlier parameter,
/// `[A](o: Gen[A], x: o.E)`, substitute the earlier argument and choose the alternative, as in dotty.
#[test]
fn dependent_arguments_of_generic_and_overloaded_methods_in_an_expansion_compile() {
    let mac = "import scala.quoted.*
trait Dep { type T }
object DInt extends Dep { type T = Int }
class Gen[A](val a: A) { type E = A; class In(val s: String); val in = new In(\"in\" + a) }
object Ov {
  def generic[A](o: Gen[A], x: o.E): String = s\"generic $x\"
  def inner[A](o: Gen[A], x: o.In): String = s\"inner ${x.s}\"
  def over(o: Dep, x: o.T): String = \"over 1\"
  def over(o: Dep, x: o.T, y: o.T): String = \"over 2\"
  def over(i: Int, s: String): String = \"over 3\"
}
object Mac {
  inline def generic: String = ${ genericImpl }
  def genericImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val fun = TypeApply(Select.unique('{ Ov }.asTerm, \"generic\"), List(TypeTree.of[Int]))
    Apply(fun, List('{ new Gen[Int](1) }.asTerm, '{ 3 }.asTerm)).asExprOf[String]
  }
  inline def inner(g: Gen[String]): String = ${ innerImpl('g) }
  def innerImpl(g: Expr[Gen[String]])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val fun = TypeApply(Select.unique('{ Ov }.asTerm, \"inner\"), List(TypeTree.of[String]))
    Apply(fun, List(g.asTerm, Select.unique(g.asTerm, \"in\"))).asExprOf[String]
  }
  inline def overloaded: String = ${ overloadedImpl }
  def overloadedImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Select.overloaded('{ Ov }.asTerm, \"over\", Nil, List('{ DInt }.asTerm, '{ 3 }.asTerm)).asExprOf[String]
  }
  inline def typeApplied: String = ${ typeAppliedImpl }
  def typeAppliedImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val args = List('{ new Gen[Int](1) }.asTerm, '{ 4 }.asTerm)
    Select.overloaded('{ Ov }.asTerm, \"generic\", List(TypeRepr.of[Int]), args).asExprOf[String]
  }
}
";
    let code = "object Use {
  def main(args: Array[String]): Unit = {
    val g = new Gen(\"a\")
    List(Mac.generic, Mac.inner(g), Mac.overloaded, Mac.typeApplied).foreach(println)
  }
}
";
    let expected = "generic 3\ninner ina\nover 1\ngeneric 4\n";
    compiles_and_prints(
        "samerunmacro-dependentgenericargs",
        &[("Mac.scala", mac), ("Use.scala", code)],
        expected,
    );
}

/// Polymorphic arguments of a macro's application without type arguments, as quicklens's
/// `copy$default$2` of a generic case class or tuple, are applied to inferred ones in transparent
/// and plain inline calls, and the program runs, as in dotty (#875).
#[test]
fn polymorphic_arguments_in_an_expansion_get_type_arguments() {
    let dir = root().join("tmp/jvm-test/samerunmacro-polyargs");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = r#"import scala.quoted.*
object Lib:
  def pick[T]: List[T] = Nil
  def take(xs: List[String]): Int = xs.size
  def bounded[T <: Comparable[T]]: Int = 7
  def takeInt(i: Int): Int = i
object Mac:
  inline def same[A](inline obj: A): A = ${ sameImpl('obj) }
  transparent inline def sameT[A](inline obj: A): A = ${ sameImpl('obj) }
  inline def picked: Int = ${ callImpl('{ "take" }, '{ "pick" }) }
  inline def bound: Int = ${ callImpl('{ "takeInt" }, '{ "bounded" }) }
  def sameImpl[A: Type](obj: Expr[A])(using Quotes): Expr[A] =
    import quotes.reflect.*
    val cls = TypeRepr.of[A].widen.typeSymbol
    val copy = cls.methodMember("copy").head
    ValDef.let(Symbol.spliceOwner, obj.asTerm) { ref =>
      val defaults = copy.paramSymss.filter(_.forall(_.isTerm)).head.indices.toList.map: i =>
        ref.select(cls.methodMember("copy$default$" + (i + 1)).head)
      Apply(ref.select(copy).appliedToTypes(TypeRepr.of[A].widen.typeArgs), defaults)
    }.asExprOf[A]
  def callImpl(f: Expr[String], arg: Expr[String])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val lib = '{ Lib }.asTerm
    Apply(Select.unique(lib, f.valueOrAbort), List(Select.unique(lib, arg.valueOrAbort))).asExprOf[Int]
"#;
    let code = "case class APoly[T](poly: T, i: Int)
object Use:
  def main(args: Array[String]): Unit =
    println(Mac.same(APoly(\"data\", 1)))
    println(Mac.sameT(APoly(\"data\", 2)))
    println(Mac.same((0, \"a\")))
    println(Mac.picked)
    println(Mac.bound)
";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
    let out = dir.join("out");
    let run = compile(&out, &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "APoly(data,1)\nAPoly(data,2)\n(0,a)\n0\n7\n");
}

/// One argument of a repeated parameter in a macro's application, also a polymorphic one and one
/// of a Java method, becomes its one element, `Lib.takeArrs([Lib.arr[Int] : Array[Int]]*)`, and
/// the program runs, as in dotty.
#[test]
fn single_arguments_of_repeated_parameters_in_an_expansion_are_elements() {
    let dir = root().join("tmp/jvm-test/samerunmacro-varargs");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = r#"import scala.quoted.*
object Lib:
  def arr[T]: Array[T] = Array(1, 2).asInstanceOf[Array[T]]
  def arrI: Array[Int] = Array(3)
  def takeArrs(a: Array[Int]*): Int = a.map(_.sum).sum
  def takeLongs(xs: Long*): String = xs.map(_.getClass).mkString
object Mac:
  inline def call(inline f: String, inline arg: String): Any = ${ callImpl('f, 'arg) }
  inline def lit(inline f: String): Any = ${ litImpl('f) }
  inline def fmt: String = ${ fmtImpl }
  def callImpl(f: Expr[String], arg: Expr[String])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    val lib = '{ Lib }.asTerm
    Apply(Select.unique(lib, f.valueOrAbort), List(Select.unique(lib, arg.valueOrAbort))).asExpr
  def litImpl(f: Expr[String])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    Apply(Select.unique('{ Lib }.asTerm, f.valueOrAbort), List(Literal(IntConstant(1)))).asExpr
  def fmtImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val mf = Ref(Symbol.requiredModule("java.text.MessageFormat"))
    Apply(Select.unique(mf, "format"), List('{ "{0}-x" }.asTerm, '{ 2 }.asTerm)).asExprOf[String]
"#;
    let code = "object Use:
  def main(args: Array[String]): Unit =
    println(Mac.call(\"takeArrs\", \"arrI\"))
    println(Mac.call(\"takeArrs\", \"arr\"))
    println(Mac.lit(\"takeLongs\"))
    println(Mac.fmt)
";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
    let out = dir.join("out");
    let run = compile(&out, &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "3\n3\nlong\n2-x\n");
}

/// A macro returning `Closure(Ident(m), None)` of a named method `m` is an error at its call under
/// `-Xcheck-macros` and compiles without it, as in dotty (`tests/neg/25198`).
#[test]
fn closures_of_named_methods_fail_under_check_macros() {
    let dir = root().join("tmp/jvm-test/samerunmacro-closures");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*
object Macros:
  transparent inline def foo: String => String = ${ fooImpl }
  private def fooImpl(using Quotes): Expr[String => String] =
    import quotes.reflect.*
    val tpe = MethodType(List(\"x\"))(_ => List(TypeRepr.of[String]), _ => TypeRepr.of[String])
    val methSym = Symbol.newMethod(Symbol.spliceOwner, \"fooImpl\", tpe)
    val meth = DefDef(methSym, { case List(List(x)) => Some(x.asInstanceOf[Term]); case _ => None })
    Block(List(meth), Closure(Ident(methSym.termRef), None)).asExprOf[String => String]
";
    let mac_file = dir.join("Mac.scala");
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    let mut stderrs = Vec::new();
    for (name, options) in [("Checked", "//> using options -Xcheck-macros\n"), ("Plain", "")] {
        let use_file = dir.join(format!("{name}.scala"));
        let code = format!("{options}object {name}:\n  val f: String => String = Macros.foo\n");
        std::fs::write(&use_file, code).expect("a caller");
        let files = [mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")];
        let run = compile(&dir.join(name), &files);
        stderrs.push((run.status.success(), String::from_utf8_lossy(&run.stderr).into_owned()));
    }
    let closures = "Checked.scala:3:";
    assert!(!stderrs[0].0 && stderrs[0].1.contains(closures), "{}", stderrs[0].1);
    assert!(stderrs[0].1.contains("Closures must refer to anonymous functions"), "{}", stderrs[0].1);
    assert!(stderrs[1].0, "{}", stderrs[1].1);
}

/// Compiles macro file `mac` and then `code`, which calls it and defines `Use`, in `dir` of
/// `tmp/jvm-test`, against the macro file's output.
fn compile_against(dir: &str, mac: &str, code: &str) -> (PathBuf, Output) {
    let dir = root().join("tmp/jvm-test").join(dir);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).expect("a test directory");
    let (mac_file, use_file, lib) = (dir.join("Mac.scala"), dir.join("Use.scala"), dir.join("lib"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let run = compile(&lib, &[mac_file.to_str().expect("a path")]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let cp = ["--cp", lib.to_str().expect("a path")];
    let run = compile_with(&cp, &dir.join("out"), &[use_file.to_str().expect("a path")]);
    (dir, run)
}

/// A local case class in an argument a macro returns or splices keeps its synthetic `equals` and
/// `hashCode` (#925). dotty compiles the ones without primitive fields to the same output and
/// refuses the others (`docs/upstream-bugs.md`).
#[test]
fn local_case_classes_in_macro_arguments_keep_their_synthetic_members() {
    let mac = "package pt
import scala.quoted.*
object M:
  inline def id[T](inline body: T): T = ${ idImpl('body) }
  def idImpl[T: Type](body: Expr[T])(using Quotes): Expr[T] = body
  inline def wrap[T](inline body: T): T = ${ wrapImpl('body) }
  def wrapImpl[T: Type](body: Expr[T])(using Quotes): Expr[T] = '{ println(\"in\"); $body }
";
    let code = "object Use:
  def main(args: Array[String]): Unit =
    println(pt.M.id { case class P(x: Int); P(1) == P(1) })
    println(pt.M.wrap { case class P(x: Int, d: Double); P(1, 2).hashCode == P(1, 2).hashCode })
    println(pt.M.id { case class P(s: String); (P(\"a\") == P(\"a\"), P(\"a\") == P(\"b\")) })
    println(pt.M.id { case class P(s: String)(val i: Int); P(\"a\")(1).copy(\"b\")(2).s })
    println(pt.M.id { case class G[T](t: T, l: List[T]); G(1, Nil) match { case G(a, b) => (a, b) } })
";
    let (dir, run) = compile_against("macro-local-case-classes", mac, code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "true\nin\ntrue\n(true,false)\nb\n(1,List())\n");
    }
}

/// The output of `Use` compiled by `compile_against` into `dir`, `None` without java.
fn run_use(dir: &Path) -> Option<String> {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{0}/out:{0}/lib:{1}", dir.display(), library.display());
    let args = ["-Xverify:all", "-Dstdout.encoding=UTF-8", "-cp", &classpath, "Use"];
    let run = Command::new("java").args(args).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// A macro reads the arguments of the annotation of a type, mapped as the type is, and of one it
/// made, as with dotty.
#[test]
fn macros_read_the_annotation_arguments_of_types() {
    let mac = "import scala.quoted.*
class ann(n: Int) extends scala.annotation.StaticAnnotation
object M:
  def k(n: Int): Int @ann(n) = n
  inline def arg[T]: String = ${ argImpl[T] }
  def argImpl[T: Type](using Quotes): Expr[String] = Expr(read(quotes.reflect.TypeRepr.of[T]))
  inline def argOf(inline x: Int): String = ${ argOfImpl('x) }
  def argOfImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(read(x.asTerm.underlyingArgument.tpe.widenTermRefByName))
  def read(using q: Quotes)(t: q.reflect.TypeRepr): String =
    import q.reflect.*
    t match
      case AnnotatedType(_, Apply(_, List(Literal(c)))) => c.value.toString
      case AnnotatedType(_, Apply(_, List(a))) => a.tpe.show
      case _ => \"none\"
  inline def made: String = ${ madeImpl }
  def madeImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    def strip(t: Term): Term = t match
      case Inlined(_, _, e) => strip(e)
      case e => e
    def make(n: Int): TypeRepr =
      AnnotatedType(TypeRepr.of[Int], Apply(strip('{ new ann(0) }.asTerm).asInstanceOf[Apply].fun, List(Literal(IntConstant(n)))))
    val (a, b) = (make(7), make(8))
    Expr(read(a) + read(b) + (a =:= b))
";
    let code = "object Use:
  val y = 1
  def main(args: Array[String]): Unit =
    println((M.arg[Int @ann(5)], M.argOf(M.k(y)), M.argOf(M.k(4)), M.made))
";
    let (dir, run) = compile_against("macro-annotation-arguments", mac, code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "(5,Use.y,4,78true)\n");
    }
}

/// A quote matching on a value of a type from a `Type[V]` parameter refers to the spliced type,
/// not to the tag, as with dotty.
#[test]
fn quotes_matching_on_values_of_type_parameter_types_compile() {
    let mac = "import scala.quoted.*
object M:
  inline def firstOf[V](p: (String, V)): String = ${ firstOfImpl[V]('p) }
  def firstOfImpl[V: Type](p: Expr[(String, V)])(using Quotes): Expr[String] =
    '{ $p match { case (k, v) => k + v } }
";
    let code = "object Use:
  def main(args: Array[String]): Unit =
    println(M.firstOf((\"a\", 1)))
";
    let (dir, run) = compile_against("macro-type-parameter-match", mac, code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "a1\n");
    }
}

/// A class path macro's quote tree has its source file, also copied by `changeOwner` or by a hole
/// filling holding it, and a block built around it is at the expansion, as with dotty (#1257,
/// #1258).
#[test]
fn positions_of_library_quotes_keep_their_source() {
    let mac = "package pq
import scala.quoted.*
object M:
  inline def lines: String = ${ linesImpl }
  def linesImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = '{ val z = 3; z }.asTerm
    val owned = q.changeOwner(Symbol.spliceOwner).pos.startLine
    val wrapped = Block(Nil, q).pos.startLine
    Expr(s\"$owned $wrapped ${q.pos.sourceFile.name} ${q.changeOwner(Symbol.spliceOwner).pos.sourceFile.name}\")
  def mk(using Quotes): Expr[Int] = '{ 1 + 2 }
  inline def inner: Int = ${ innerImpl }
  def innerImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val e = '{ 10 * ${ Block(Nil, mk.asTerm).asExprOf[Int] } }
    val acc = new TreeAccumulator[List[Int]]:
      def foldTree(found: List[Int], t: Tree)(owner: Symbol): List[Int] = t match
        case Apply(Select(_, \"+\"), _) => t.pos.startLine :: found
        case _ => foldOverTree(found, t)(owner)
    Expr(acc.foldTree(Nil, e.asTerm)(Symbol.spliceOwner).head)
";
    let code = "object Use:\n  def main(args: Array[String]): Unit = println((pq.M.lines, pq.M.inner))\n";
    let (dir, run) = compile_against("macro-library-quote-positions", mac, code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "(6 1 Mac.scala Mac.scala,10)\n");
    }
}

/// Inline methods of another file of the run whose bodies hold quotes, one with a quote in a
/// splice, at offsets beyond the end of the file of the macro implementations that call them: the
/// implementations, read from their TASTy, keep the quotes in the inline methods' source, and the
/// program prints dotty's output, the quote's position that of the macro call (#1305).
#[test]
fn quotes_inlined_from_another_file_of_the_run_keep_their_source() {
    let pad =
        "// xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
    let m = format!("import scala.quoted.*\n{}{M_BODY}", pad.repeat(4));
    let sources = [("M.scala", m.as_str()), ("U.scala", U_IMPLS), ("Use.scala", U_USE)];
    let expected =
        "(scala.collection.immutable.List[scala.Int],scala.List.apply[scala.Int](1),Use.scala:0:78)\n";
    compiles_and_prints("samerunmacro-inlined-quotes", &sources, expected);
}

/// The inline methods with quotes of `quotes_inlined_from_another_file_of_the_run_keep_their_source`.
const M_BODY: &str = "object M {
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

/// The macros whose implementations call the methods of [`M_BODY`].
const U_IMPLS: &str = "import scala.quoted.*
object N {
  def impl(using Quotes): Expr[String] = Expr(M.direct(0))
  inline def name: String = ${ impl }
  def nestedImpl(using Quotes): Expr[String] = Expr(M.nested)
  inline def nested: String = ${ nestedImpl }
  def whereImpl(using Quotes): Expr[String] = Expr(M.where)
  inline def where: String = ${ whereImpl }
}
";

/// Calls the macros of [`U_IMPLS`].
const U_USE: &str =
    "object Use { def main(args: Array[String]): Unit = println((N.name, N.nested, N.where)) }\n";

/// Quotes of an inline method that inlines one of a third file, its argument a quote, read by a
/// macro implementation from its TASTy: the argument lies in the source of the calling method,
/// not the called one; the spans lie inside the file of the implementation (`K`, `M`) or past its
/// end (`FarK`, `FarM`), where they are on its last line. The program prints dotty's output.
#[test]
fn nested_inlined_quotes_keep_the_sources_of_their_parts() {
    let pad = format!("// {}\n", "0".repeat(90)).repeat(12);
    let far = |text: &str| text.replacen('\n', &format!("\n{pad}"), 1).replace("object ", "object Far");
    let (far_k, far_m) = (far(NEST_K), far(NEST_M).replace("K.k", "FarK.k"));
    let sources = [
        ("K.scala", NEST_K),
        ("M.scala", NEST_M),
        ("FarK.scala", far_k.as_str()),
        ("FarM.scala", far_m.as_str()),
        ("U.scala", NEST_IMPLS),
        ("Use.scala", NEST_USE),
    ];
    let expected = "K.scala:3:13 7@M.scala:3:18 3@M.scala:3:22 2@K.scala:3:22\n\
        FarK.scala:17:467 7@FarM.scala:17:475 3@FarM.scala:17:479 2@FarK.scala:17:476\n";
    compiles_and_prints("samerunmacro-nested-quote-sources", &sources, expected);
}

/// The inner inline method of `nested_inlined_quotes_keep_the_sources_of_their_parts`.
const NEST_K: &str = "import scala.quoted.*
object K {
  inline def k(e: Expr[Int])(using Quotes): Expr[List[Int]] = '{ List($e, 2) }
}
";

/// The outer inline method of `nested_inlined_quotes_keep_the_sources_of_their_parts`.
const NEST_M: &str = "import scala.quoted.*
object M {
  inline def m(e: Expr[Int])(using Quotes): Expr[List[Int]] = K.k('{ $e + 3 })
}
";

/// The macros printing the positions of the quotes of [`NEST_M`] and its far copy.
const NEST_IMPLS: &str = "import scala.quoted.*
object N {
  def lits(using q: Quotes)(e: Expr[Any]): String =
    import q.reflect.*
    def at(t: Tree): String = s\"${t.pos.sourceFile.name}:${t.pos.startLine}:${t.pos.startColumn}\"
    val out = scala.collection.mutable.ListBuffer(at(e.asTerm))
    new TreeTraverser {
      override def traverseTree(t: Tree)(o: Symbol): Unit =
        t match { case Literal(c) => out += s\"${c.value}@${at(t)}\"; case _ => }
        super.traverseTree(t)(o)
    }.traverseTree(e.asTerm)(Symbol.spliceOwner)
    out.mkString(\" \")
  def nearImpl(using Quotes): Expr[String] = Expr(lits(M.m('{ 7 })))
  inline def near: String = ${ nearImpl }
  def farImpl(using Quotes): Expr[String] = Expr(lits(FarM.m('{ 7 })))
  inline def far: String = ${ farImpl }
}
";

/// Calls the macros of [`NEST_IMPLS`].
const NEST_USE: &str =
    "object Use { def main(args: Array[String]): Unit = { println(N.near); println(N.far) } }\n";

/// An inline method of a quote holding a `2`.
const REPORT_QUOTE: &str = "import scala.quoted.*
object M {
  inline def w(using Quotes): Expr[List[Int]] = '{ List(1, 2) }
}
";

/// Macros warning at the `2` of the quote of `REPORT_QUOTE` and at their argument.
const REPORT_MACROS: &str = "import scala.quoted.*
object N {
  def impl(using q: Quotes): Expr[String] =
    import q.reflect.*
    var at: Option[Position] = None
    new TreeTraverser {
      override def traverseTree(t: Tree)(o: Symbol): Unit =
        t match { case Literal(IntConstant(2)) => at = Some(t.pos); case _ => }
        super.traverseTree(t)(o)
    }.traverseTree(M.w.asTerm)(Symbol.spliceOwner)
    report.warning(\"here\", at.get)
    Expr(\"ok\")
  inline def where: String = ${ impl }
  def argImpl(x: Expr[Int])(using q: Quotes): Expr[Int] =
    import q.reflect.*
    report.warning(\"arg\", x.asTerm.pos)
    x
  inline def arg(inline x: Int): Int = ${ argImpl('x) }
}
";

/// A macro warning at a tree of a quote of an inline method of another file, or at an argument in
/// the body of an inline method, warns at the outermost inline call, as dotty's (#1320).
#[test]
fn reports_inside_quotes_of_other_files_are_at_the_inline_call() {
    let use_ = "object Use {
  inline def a: Int = N.arg(41 + 1)
  def main(args: Array[String]): Unit = println((N.where, a))
}
";
    let sources = [("M.scala", REPORT_QUOTE), ("U.scala", REPORT_MACROS), ("Use.scala", use_)];
    let (dir, run) = compile_sources("samerunmacro-report-in-quote", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    for at in ["warning: ", "Use.scala:3:51: here", "Use.scala:3:58: arg"] {
        assert!(stderr.contains(at), "{stderr}");
    }
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "(ok,42)\n");
    }
}

/// A macro warning moved to the outermost inline call is silenced by a `@nowarn` around its
/// position in the file or around an inline call around it in that file, not by one around the
/// call alone when the position is in another file's quote; it hides a later warning at that
/// position, as dotty's (#1320).
#[test]
fn nowarn_silences_reports_in_inlined_code_as_dotty() {
    let use_ = "import scala.annotation.nowarn
object Use {
  inline def b: Int = N.arg(1 + 1)
  @nowarn inline def a: Int = N.arg(41 + 1)
  @nowarn inline def c: Int = b
  @nowarn def d: Int = b
  @nowarn def e: String = N.where
  def g: String = N.where
  def main(args: Array[String]): Unit = println((a, c, d, e, g))
}
";
    let sources = [("M.scala", REPORT_QUOTE), ("U.scala", REPORT_MACROS), ("Use.scala", use_)];
    let (_, run) = compile_sources("samerunmacro-report-nowarn", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    assert!(stderr.contains("Use.scala:7:28: here"), "{stderr}");
    assert!(!stderr.contains(": arg") && !stderr.contains("Use.scala:8"), "{stderr}");
}

/// A quote without holes and definitions unpickled twice, and a tree `changeOwner` leaves as it
/// is, are the same tree, as dotty's `QuotesCache` and `changeNonLocalOwners` give it; such a tree
/// placed twice in an expansion runs twice (#1267).
#[test]
fn quotes_without_holes_are_unpickled_once() {
    let mac = "package pe
import scala.quoted.*
object M:
  inline def eqs: String = ${ eqsImpl }
  def mk(using Quotes): Expr[Int] = '{ println(\"x\"); 1 + 2 }
  def eqsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val (m1, m2) = (mk, mk)
    val t = '{ 1 + 2 }.asTerm
    Expr(List(m1 == m2, m1.asTerm == m2.asTerm, t.changeOwner(Symbol.spliceOwner) == t).mkString(\" \"))
  inline def twice: Int = ${ twiceImpl }
  def twiceImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val (a, b) = (mk, mk)
    val t = '{ println(\"t\"); 4 }.asTerm
    Block(List(a.asTerm, b.asTerm, t, t.changeOwner(Symbol.spliceOwner)), '{ $a + $b }.asTerm).asExprOf[Int]
";
    let code = "object Use:
  def main(args: Array[String]): Unit =
    println(pe.M.eqs)
    println(pe.M.twice)
";
    let (dir, run) = compile_against("macro-quote-cache", mac, code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "true true true\nx\nx\nt\nt\nx\nx\n6\n");
    }
}

/// A value, parameter or class of a quote or an argument used outside the tree that defines it is
/// dotty's error at the macro call (`Splicer.checkEscapedVariables`).
#[test]
fn variables_escaping_their_quote_are_errors() {
    let mac = "package leak
import scala.quoted.*
object L:
  inline def escape(): Int = ${ escapeImpl }
  def escapeImpl(using Quotes): Expr[Int] =
    var out: Expr[Int] = null
    '{ val x = 1; ${ out = 'x; '{ println(\"a\") } } }
    '{ println(\"b\"); $out }
  inline def lambda(): Int = ${ lambdaImpl }
  def lambdaImpl(using Quotes): Expr[Int] =
    var out: Expr[Int] = null
    '{ (y: Int) => ${ out = 'y; 'y } }
    '{ $out + 1 }
  inline def last(inline b: Int): Int = ${ lastImpl('b) }
  def lastImpl(b: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    def go(t: Term): Term = t match
      case Inlined(_, _, e) => go(e)
      case Block(_, e) => e
    go(b.asTerm).asExprOf[Int]
";
    let code = "object Use:\n  val a = leak.L.escape()\n  val b = leak.L.lambda()\n  \
                val c = leak.L.last { class C { def i = 2 }; new C().i }\n";
    let (_, run) = compile_against("macro-escaped-variables", mac, code);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    for (line, what) in [(2, "value x"), (3, "parameter y"), (4, "class C")] {
        let msg = format!("a reference to {what} was used outside the scope where it was defined");
        assert!(stderr.contains(&msg) && stderr.contains(&format!("Use.scala:{line}:")), "{stderr}");
    }
}

/// A macro sees an operation on an expanded inline call unfolded unless a type changed, as that of
/// a call without parameters does; an `inline` argument substituted in an inline method is folded
/// (#1442).
#[test]
fn operations_on_expanded_inline_calls_are_folded_as_dotty_does() {
    let mac = "import scala.quoted.*
object I {
  inline def two(x: Int): Int = x + x
  transparent inline def tr(x: Int): Int = x + x
  inline def bi: Int = 2
  inline def str: String = \"a\"
  inline def nested(inline x: Boolean): Boolean = x && true
}
object M {
  inline def at(inline v: Any): String = ${ a('v) }
  inline def by(v: Any): String = ${ a('v) }
  inline def via(inline v: Int): String = at(v + 1 == 3)
  def a(v: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Expr(v.asTerm.underlyingArgument.show)
  }
}
";
    let calls = [
        ("M.at(I.two(1) == 2)", "(2: scala.Int).==(2)"),
        ("M.by(I.two(1) == 2)", "(2: scala.Int).==(2)"),
        ("M.at(I.two(1) + 1 == 3)", "(2: scala.Int).+(1).==(3)"),
        ("M.at(-I.two(1))", "(2: scala.Int).unary_-"),
        ("M.at(I.nested(I.two(1) == 2))", "((2: scala.Int).==(2).&&(true): scala.Boolean)"),
        ("M.at(I.tr(1) == 2)", "true"),
        ("M.via(I.two(1))", "true"),
        ("M.at(-I.bi)", "-2"),
        ("M.at(1 + I.bi)", "3"),
        ("M.at(I.bi + 1)", "(2: scala.Int).+(1)"),
        ("M.at(I.str + \"b\")", "(\"a\": scala.Predef.String).+(\"b\")"),
    ];
    let printed: String = calls.iter().map(|(call, _)| format!("    println({call})\n")).collect();
    let code = format!("object Use {{\n  def main(args: Array[String]): Unit = {{\n{printed}  }}\n}}\n");
    let expected: String = calls.iter().map(|(_, shown)| format!("{shown}\n")).collect();
    prints_both_ways("samerunmacro-folded", mac, &code, &expected);
}

/// A macro recursing without end in `typeCheckErrors` is refused for its stack overflow, on every
/// platform, where dotty fails on the stack trace in its message (`tests/neg/stackoverflowmacro`).
#[test]
fn macros_overflowing_the_stack_are_refused() {
    let dir = root().join("tmp/jvm-test/samerunmacro-overflow");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "import scala.quoted.*
transparent inline def stackOverflowMacro: Int = ${ StackOverflowMacro.impl }
object StackOverflowMacro:
  def impl(using Quotes): Expr[Int] = '{ ${impl} + ${impl} }
";
    let code =
        "object Use:\n  def Test = scala.compiletime.testing.typeCheckErrors(\"stackOverflowMacro\")\n";
    let (mac_file, use_file) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let run =
        compile(&dir.join("out"), &[mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("a macro implementation that overflows the stack"), "{stderr}");
}

/// A file calling a macro of the class path, which counts its expansions in a module, and one of
/// the run compiles after the macro's file in the macro VM of the first run (#889): the class
/// path's macro expands a second time with the module of the first, as dotty's suspended run
/// keeps its macro class loader, and the program prints `(2,2)`, as dotty's does.
#[test]
fn macros_of_the_class_path_and_of_the_run_expand_in_one_vm() {
    let local = "package app
import scala.quoted.*
object Local:
  inline def two: Int = ${ twoImpl }
  def twoImpl(using Quotes): Expr[Int] = Expr(2)
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit = println((lib.Lib.one, Local.two))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-classpath");
    let sources = [("Local.scala", local), ("Main.scala", main)];
    let Some(out) = run_against_lib(&dir, COUNTING_LIB, &sources) else { return };
    assert_eq!(out, "(2,2)\n");
}

/// Class path macros whose quotes define local classes with members of a spliced type `V`
/// (#1075): a field, a `var`, a method parameter, a nested class, a type alias member, a
/// polymorphic method and an `Array[V]` parameter; the selections of those members, signed with
/// `V` an abstract type (erased to `Object`, `Array[V]` as a generic array),
/// resolve after `V` is spliced, and the program prints what dotty's prints.
#[test]
fn local_classes_with_members_of_spliced_types_in_quotes_expand() {
    let lib = "package lib
import scala.quoted.*
object Lib:
  inline def box[V](v: V): String = ${ boxImpl[V]('v) }
  def boxImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box(val x: V) { def get: V = x }
      val b = new Box($v)
      val o: Option[V] = Some(b.get)
      o.map(_.toString).getOrElse(\"\")
    }
  inline def members[V](v: V): String = ${ membersImpl[V]('v) }
  def membersImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Cell(var x: V)
      class Box { type T = V; def put(y: V, n: Int): String = n.toString; def id(y: T): T = y }
      class Outer { class Inner(val x: V) }
      class Poly { def pair[W](a: V, w: W): (V, W) = (a, w) }
      class Arr { def n(a: Array[V]): Int = if a == null then -1 else a.length }
      val c = new Cell($v)
      c.x = $v
      val o = new Outer
      val parts = List(c.x.toString, new Box().put($v, 1), new Box().id($v).toString)
      val more = List(new o.Inner($v).x.toString, new Poly().pair($v, 2).toString, new Arr().n(null))
      (parts ++ more).mkString(\";\")
    }
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit =
    println(lib.Lib.box((1, \"x\")))
    println(lib.Lib.members((1, \"x\")))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-spliced-members");
    let Some(out) = run_against_lib(&dir, lib, &[("Main.scala", main)]) else { return };
    assert_eq!(out, "(1,x)\n(1,x);1;(1,x);(1,x);((1,x),2);-1\n");
}

/// The macros of a library whose quotes define a local class with `f(a: V)` beside
/// `f(a: (Int, String))`.
const CLASHING_LIB: &str = "package lib
import scala.quoted.*
object Lib:
  inline def overload[V](v: V): String = ${ overloadImpl[V]('v) }
  def overloadImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f(a: V): String = \"V\"; def f(a: (Int, String)): String = \"T\" }
      new Box().f($v) + new Box().f((1, \"y\"))
    }
  inline def shaped[V](v: V): String = ${ shapedImpl[V]('v) }
  def shapedImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f(a: V): String = \"V\"; def f(a: (Int, String)): String = \"T\" }
      val o: Option[V] = None
      new Box().f($v) + new Box().f((1, \"y\")) + o.size
    }
";

/// Class path macros whose quoted local class gets two methods `f(a: (Int, String))` once `V` is
/// spliced as `(Int, String)` are refused with E120 at their calls, as dotty 3.10.1 refuses them
/// (scala/scala3#26307), whether the class's block mentions `V` only in its members (#1076) or
/// also beside them (#1318).
#[test]
fn quoted_local_classes_clashing_after_splicing_are_refused() {
    let main = "package app
object Main:
  def main(args: Array[String]): Unit =
    println(lib.Lib.overload((1, \"x\")))
    println(lib.Lib.shaped((1, \"x\")))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-spliced-clashes");
    let run = compile_against_lib(&dir, CLASHING_LIB, &[("Main.scala", main)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let clash = "Conflicting definitions:\ndef f(a: (Int, String)): String in class Box and\n";
    assert!(stderr.contains(&format!("Main.scala:4:28: {clash}")), "{stderr}");
    assert!(stderr.contains(&format!("Main.scala:5:26: {clash}")), "{stderr}");
}

/// Class path macros whose quoted anonymous class gets a member that overrides a final one or
/// one without `override` once `V` is spliced as `Int` are refused with E164 at their calls, as
/// dotty 3.10.1 refuses them (#1331).
#[test]
fn quoted_local_classes_overriding_wrongly_after_splicing_are_refused() {
    let lib = "package lib
import scala.quoted.*
abstract class Fin { final def f(x: Int): String = \"Fin\" }
trait Foo { def f(x: Int): String = \"Foo\" }
object Lib:
  inline def fin[V](v: V): String = ${ finImpl[V] }
  def finImpl[V: Type](using Quotes): Expr[String] =
    '{ val o: Fin = new Fin { def f(x: V): String = \"V\" }; o.f(1) }
  inline def over[V](v: V): String = ${ overImpl[V] }
  def overImpl[V: Type](using Quotes): Expr[String] =
    '{ val o: Foo = new Foo { def f(x: V): String = \"V\" }; o.f(1) }
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit =
    println(lib.Lib.fin(2))
    println(lib.Lib.over(3))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-spliced-overrides");
    let run = compile_against_lib(&dir, lib, &[("Main.scala", main)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("Main.scala:4:23: error overriding method f in class Fin"), "{stderr}");
    assert!(stderr.contains("Main.scala:5:24: error overriding method f in trait Foo"), "{stderr}");
}

/// Class path macros whose quoted local classes have members of the spliced type `V` used as
/// `V` (`param`) and as the spliced type (`cell`) run and print what dotty 3.10.1 prints; dotty
/// 3.9.0 fails `param` with a `VerifyError` and refuses `cell` (E007), `docs/upstream-bugs.md` 150.
#[test]
fn quoted_local_classes_with_members_of_spliced_types_run_as_in_dotty_3_10() {
    let lib = "package lib
import scala.quoted.*
object Lib:
  inline def param[V](v: V): String = ${ paramImpl[V]('v) }
  def paramImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class B { def f(a: V): String = { val b: V = a; List[V](b, a).toString } }
      new B().f($v)
    }
  inline def cell[V](v: V): String = ${ cellImpl[V]('v) }
  def cellImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Cell(val x: V) { def get: V = x }
      new Cell($v).get.toString
    }
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit =
    println(lib.Lib.param(2))
    println(lib.Lib.cell((1, \"x\")))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-spliced-params");
    let Some(out) = run_against_lib(&dir, lib, &[("Main.scala", main)]) else { return };
    assert_eq!(out, "List(2, 2)\n(1,x)\n");
}

/// Compiles `lib_code` into `dir`/lib, then the other `sources` (name and code) against it into
/// `dir`/out, and runs `app.Main`; its output, or none without `java`.
fn run_against_lib(dir: &Path, lib_code: &str, sources: &[(&str, &str)]) -> Option<String> {
    let run = compile_against_lib(dir, lib_code, sources);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib.display(), library.display());
    let run =
        Command::new("java").args(["-Xverify:all", "-cp", &classpath, "app.Main"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// Compiles `lib_code` into `dir`/lib, then the other `sources` (name and code) against it into
/// `dir`/out; the second compile's outcome.
fn compile_against_lib(dir: &Path, lib_code: &str, sources: &[(&str, &str)]) -> Output {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).expect("a test directory");
    let lib_file = dir.join("Lib.scala");
    std::fs::write(&lib_file, lib_code).expect("a source");
    let paths: Vec<PathBuf> = sources.iter().map(|(name, _)| dir.join(name)).collect();
    for (path, (_, code)) in paths.iter().zip(sources) {
        std::fs::write(path, code).expect("a source");
    }
    let files: Vec<&str> = paths.iter().map(|p| p.to_str().expect("a path")).collect();
    let (lib, out) = (dir.join("lib"), dir.join("out"));
    let run = compile_with(&["--no-javac"], &lib, &[lib_file.to_str().expect("a path")]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    compile_with(&["--no-javac", "--cp", lib.to_str().expect("a path")], &out, &files)
}

/// A class path macro counting its expansions, called in a file of the first run and in one it
/// suspends (`Main` calls `Local.two`): the first file is typed once, its call expanding once, and
/// the suspended one's calls expand in both runs, so that the program prints `(1,3,2)`, as dotty's
/// does (#890).
#[test]
fn files_kept_beside_suspended_ones_expand_their_macros_once() {
    let local = "package app
import scala.quoted.*
object Local:
  val first: Int = lib.Lib.one
  inline def two: Int = ${ twoImpl }
  def twoImpl(using Quotes): Expr[Int] = Expr(2)
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit = println((Local.first, lib.Lib.one, Local.two))
";
    let dir = root().join("tmp/jvm-test/samerunmacro-kept");
    let sources = [("Local.scala", local), ("Main.scala", main)];
    let Some(out) = run_against_lib(&dir, COUNTING_LIB, &sources) else { return };
    assert_eq!(out, "(1,3,2)\n");
}

/// A class path macro counting its expansions in a module.
const COUNTING_LIB: &str = "package lib
import scala.quoted.*
object Lib:
  var n = 0
  inline def one: Int = ${ oneImpl }
  def oneImpl(using Quotes): Expr[Int] = { n += 1; Expr(n) }
";

/// A class path macro counting its expansions, called in a file that a chain of local macros
/// (`Main` calls `B.mb`, `B` calls `A.ma`) suspends twice: dotty compiles the third run with a new
/// macro class loader, whose module of the class path counts from 0 again, and prints
/// `(1,20,10,1)`; so does the program, its macro VM starting the class path's classes again (#891).
#[test]
fn third_runs_of_suspended_files_start_the_class_path_again() {
    let dir = root().join("tmp/jvm-test/samerunmacro-third");
    let Some(out) = run_third_run(&dir, COUNTING_LIB) else { return };
    assert_eq!(out, "(1,20,10,1)\n");
}

/// The same with a class path macro that runs a lambda, makes an object it drops and keeps
/// objects of its class `Box` in its own module, where each new module makes them again: dotty
/// prints `(203,20,10,203)` (#901).
#[test]
fn third_runs_start_the_class_path_again_once_its_objects_are_dead() {
    let lib = "package lib
import scala.quoted.*
final class Box(val n: Int)
object Boxes:
  var made: List[Box] = Nil
  val first = Box(1)
object Lib:
  var n = 0
  inline def one: Int = ${ oneImpl }
  def oneImpl(using Quotes): Expr[Int] =
    n += 1
    Boxes.made ::= Box(n)
    Expr(List(n).map(_ + 100).head + Boxes.made.map(_.n + 100).sum + Boxes.first.n)
";
    let dir = root().join("tmp/jvm-test/samerunmacro-third-dead");
    let Some(out) = run_third_run(&dir, lib) else { return };
    assert_eq!(out, "(203,20,10,203)\n");
}

/// Compiles `lib_code` into `dir`/lib, then against it a chain of local macros (`Main` calls
/// `B.mb`, `B` calls `A.ma`) that suspends `Main` twice, `A` and `Main` calling `lib.Lib.one`, and
/// runs `Main`; its output, unless a tool is missing.
fn run_third_run(dir: &Path, lib_code: &str) -> Option<String> {
    let a = "package app
import scala.quoted.*
object A:
  val fromLib: Int = lib.Lib.one
  inline def ma: Int = ${ maImpl }
  def maImpl(using Quotes): Expr[Int] = Expr(10)
";
    let b = "package app
import scala.quoted.*
object B:
  val fromA: Int = A.ma
  inline def mb: Int = ${ mbImpl }
  def mbImpl(using Quotes): Expr[Int] = Expr(20)
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit = println((lib.Lib.one, B.mb, B.fromA, A.fromLib))
";
    run_against_lib(dir, lib_code, &[("A.scala", a), ("B.scala", b), ("Main.scala", main)])
}

/// A class path macro reading an `@static` value, which its companion class's static initializer
/// sets, called in each of three runs of suspended files: dotty's new macro class loader of the
/// third run sets it again and prints `(101,101,20,10)`; the macro VM, which runs no static
/// initializer again, refuses the third run.
#[test]
fn third_runs_after_static_initializers_of_the_class_path_are_refused() {
    let lib = "package lib
import scala.quoted.*
import scala.annotation.static
class Lib
object Lib:
  @static val base: Int = 100
  var n = 0
  inline def one: Int = ${ oneImpl }
  def oneImpl(using Quotes): Expr[Int] = { n += 1; Expr(base + n) }
";
    let dir = root().join("tmp/jvm-test/samerunmacro-third-static");
    assert_third_run_refused(&dir, lib, "lib.Lib has a static initializer");
}

/// A class path macro keeping an object of its class `Box` in the system properties and testing
/// the one kept before, called in each of three runs of suspended files: dotty's new macro class
/// loader of the third run sees an object of another loader's `Box` and prints
/// `(none,other,20,10)`; the macro VM, whose `Box` would stay the same class, refuses the third
/// run, as it does while any object of a class path class other than a module is alive.
#[test]
fn third_runs_after_objects_of_the_class_path_were_made_are_refused() {
    let lib = "package lib
import scala.quoted.*
final class Box(val n: Int)
object Lib:
  inline def one: String = ${ oneImpl }
  def oneImpl(using Quotes): Expr[String] =
    val props = System.getProperties
    val seen = props.get(\"lib.box\") match
      case b: Box => s\"box${b.n}\"
      case null => \"none\"
      case _ => \"other\"
    props.put(\"lib.box\", new Box(seen.length))
    Expr(seen)
";
    let dir = root().join("tmp/jvm-test/samerunmacro-third-objects");
    assert_third_run_refused(&dir, lib, "objects of lib.Box are still alive");
}

/// A class path macro keeping its module in the system properties beside an object of its class
/// `Box` in that module: dotty prints `(0,1,20,10)`, the old module's `Box` read in the third run;
/// the macro VM, which clears the old module to free the object, refuses the third run.
#[test]
fn third_runs_after_a_module_of_the_class_path_was_kept_are_refused() {
    let lib = "package lib
import scala.quoted.*
final class Box(val n: Int)
object Lib extends java.util.function.Supplier[Integer]:
  val box = Box(1)
  def get: Integer = box.n
  inline def one: Int = ${ oneImpl }
  def oneImpl(using Quotes): Expr[Int] =
    val props = System.getProperties
    val seen = props.get(\"lib.module\") match
      case s: java.util.function.Supplier[?] => s.get.asInstanceOf[Integer].intValue
      case _ => 0
    props.put(\"lib.module\", this)
    Expr(seen)
";
    let dir = root().join("tmp/jvm-test/samerunmacro-third-module");
    assert_third_run_refused(&dir, lib, "lib.Lib$ is still referred to");
}

/// Compiles `lib_code` into `dir`/lib, then against it a chain of local macros (`Main` calls
/// `B.mb`, `B` calls `A.ma`) that suspends `Main` twice, each file calling `lib.Lib.one`, and
/// checks that the third run is refused for `why`.
fn assert_third_run_refused(dir: &Path, lib_code: &str, why: &str) {
    let a = "package app
import scala.quoted.*
object A:
  val fromLib = lib.Lib.one
  inline def ma: Int = ${ maImpl }
  def maImpl(using Quotes): Expr[Int] = Expr(10)
";
    let b = "package app
import scala.quoted.*
object B:
  val fromA: Int = A.ma
  inline def mb: Int = ${ mbImpl }
  def mbImpl(using Quotes): Expr[Int] = Expr(20)
";
    let main = "package app
object Main:
  def main(args: Array[String]): Unit = println((A.fromLib, lib.Lib.one, B.mb, B.fromA))
";
    let run = compile_against_lib(dir, lib_code, &[("A.scala", a), ("B.scala", b), ("Main.scala", main)]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("a third run of suspended files, which dotty runs with a new"), "{stderr}");
    assert!(stderr.contains(why), "{stderr}");
}

/// A `transparent inline given` expanding a macro of the run, found by `summon` in another file:
/// the caller compiles after the macro's file, as dotty suspends it, and runs.
#[test]
fn macros_of_the_run_in_implicit_candidates_expand_after_their_file_compiles() {
    let dir = root().join("tmp/jvm-test/samerunmacro-given");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let mac = "package ps
import scala.quoted.*
trait TC:
  def name: String
object Mac:
  transparent inline given tc: TC = ${ tcImpl }
  def tcImpl(using Quotes): Expr[TC] = '{ new TC { def name = \"made\" } }
";
    let code = "package ps
import Mac.given
object Use:
  def main(args: Array[String]): Unit = println(summon[TC].name)
";
    let (mac_file, use_file, out) = (dir.join("Mac.scala"), dir.join("Use.scala"), dir.join("out"));
    std::fs::write(&mac_file, mac).expect("Mac.scala");
    std::fs::write(&use_file, code).expect("Use.scala");
    let run = compile(&out, &[mac_file.to_str().expect("a path"), use_file.to_str().expect("a path")]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run = Command::new("java").args(["-cp", &classpath, "ps.Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "made\n");
}

/// The macro of a given that only an ineligible extension container needs, one that takes the receiver
/// by what the case knows, does not run (#1363).
#[test]
fn macros_of_givens_of_ineligible_containers_do_not_run() {
    let mac = "import scala.quoted.*
object Mac:
  var runs = 0
  def evImpl(using Quotes): Expr[Ev] = { runs += 1; '{ Ev() } }
  def runsImpl(using Quotes): Expr[Int] = { runs += 1; Expr(runs) }
  transparent inline def count: Int = ${ runsImpl }
";
    let ev = "class Ev
object Ev { transparent inline given Ev = ${ Mac.evImpl } }
";
    let code = "enum Is[T] { case AnInt extends Is[Int] }
class Sh[A]
object Sh { given ints: (e: Ev) => Ints = Ints(); given all: All = All() }
class Ints { extension (s: Sh[Int]) def foo: String = \"ints\" }
class All { extension [A](s: Sh[A]) def foo: String = \"all\" }
object Use:
  def h[X](w: Is[X], s: Sh[X]): String = w match { case Is.AnInt => s.foo + Mac.count }
  def main(args: Array[String]): Unit = println(h(Is.AnInt, Sh[Int]()))
";
    let sources = [("Mac.scala", mac), ("Ev.scala", ev), ("Use.scala", code)];
    compiles_and_prints("samerunmacro-ineligible", &sources, "all1\n");
}

const PROJECTION_MAC: &str = "package lib
import scala.quoted.*
class C:
  type Pair[X] = (X, X)
class D:
  def k(c: C#Pair[Int]): Unit = ()
object M:
  inline def probe: String = ${ probeImpl }
  def probeImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val d = TypeRepr.of[D]
    Expr(d.memberType(d.typeSymbol.methodMember(\"k\").head).show)
";

const PROJECTION_USE: &str = "object Use { def main(args: Array[String]): Unit = println(lib.M.probe) }\n";

/// A macro shows the type of a parameter declared with a projection to an alias of a class: in
/// the run that typed its source, the declaration the suspended file reads has the alias's
/// right-hand side; from the class path the projection stays; both as with dotty (#1062).
#[test]
fn projections_of_the_run_are_reduced_and_those_of_the_class_path_kept() {
    let sources = [("P.scala", PROJECTION_MAC), ("Use.scala", PROJECTION_USE)];
    let one_run = "(c: scala.Tuple2[scala.Int, scala.Int])scala.Unit\n";
    compiles_and_prints("samerunmacro-projection", &sources, one_run);

    let (dir, run) = compile_against("samerunmacro-projection-cp", PROJECTION_MAC, PROJECTION_USE);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "(c: lib.C#Pair[scala.Int])scala.Unit\n");
    }
}

/// Checks that `Use` of `code` prints `expected`, with `mac` compiled in its run and before it.
fn prints_both_ways(name: &str, mac: &str, code: &str, expected: &str) {
    compiles_and_prints(name, &[("Mac.scala", mac), ("Use.scala", code)], expected);
    let (dir, run) = compile_against(&format!("{name}-cp"), mac, code);
    assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, expected, "{name} against the class path");
    }
}

/// Super calls of a trait in a quote, alone and beside a trait of the unit, reach the class the
/// expansion mixes it into (#1352).
#[test]
fn super_calls_of_quoted_traits_reach_the_mixed_in_class() {
    let mac = r#"package lib
import scala.quoted.*
class Base { def f(x: Int): String = "Base" }
trait Outside extends Base { override def f(x: Int): String = "O" + super.f(x) }
object Lib:
  inline def stacked: String = ${ stackedImpl }
  def stackedImpl(using Quotes): Expr[String] =
    '{
      trait St extends Base { abstract override def f(x: Int): String = "S" + super.f(x) }
      new Base with St {}.f(1)
    }
  inline def spliced(inline s: String): String = ${ splicedImpl('s) }
  def splicedImpl(s: Expr[String])(using Quotes): Expr[String] =
    val inner = '{ trait T extends Base { override def f(x: Int): String = $s + super.f(x) }; (new Base with T).f(3) }
    '{ val o = new Base with Outside; o.f(1) + $inner }
"#;
    let code = r#"object Use:
  def main(args: Array[String]): Unit = println(lib.Lib.stacked + " " + lib.Lib.spliced("x"))
"#;
    prints_both_ways("samerunmacro-super", mac, code, "SBase OBasexBase\n");
}

/// A class nested in a local class of a quote or of an inline method calls a member of the outer
/// class's parent (`C.super.f`); dotty's expansions fail with a `LinkageError`
/// (`docs/upstream-bugs.md`, 169).
#[test]
fn nested_classes_of_expansions_call_the_outer_class_parent() {
    let body = r#"
      class C extends Base {
        class In { def g: String = C.super.f(2) }
        override def f(x: Int): String = "C"
      }
      val c = new C
      new c.In().g
"#;
    let mac = format!(
        "package lib
import scala.quoted.*
class Base {{ def f(x: Int): String = \"Base\" }}
object Lib {{
  inline def quoted: String = ${{ quotedImpl }}
  def quotedImpl(using Quotes): Expr[String] = '{{{body}}}
  inline def inlined: String = {{{body}}}
}}
"
    );
    let code = r#"object Use:
  def main(args: Array[String]): Unit = println(lib.Lib.quoted + " " + lib.Lib.inlined)
"#;
    prints_both_ways("samerunmacro-outer-super", &mac, code, "Base Base\n");
}

/// Local classes of inline methods expanded in the run that defines them, no file suspended, call
/// the members of the outer class's parents, stacked, generic and overloaded (#1352).
#[test]
fn super_calls_of_local_classes_inlined_in_their_run_reach_the_parents() {
    let lib = r#"class Base {
  def f(x: Int): String = "Base" + x
  def f(s: String): String = "BaseS" + s
}
trait M1 extends Base { override def f(x: Int): String = "M1" + super.f(x) }
trait M2 extends Base { override def f(x: Int): String = "M2" + super.f(x) }
class Gen[T] { def h(t: T): String = "Gen" + t }
trait GM[T] extends Gen[T] { override def h(t: T): String = "GM" + super.h(t) }
object Lib {
  inline def stacked: String = {
    class C extends Base with M1 with M2 {
      class In { def r: String = List(C.super.f(2), C.super.f("s"), C.super[M1].f(4)).mkString(" ") }
      override def f(x: Int): String = "C"
      override def f(x: String): String = "Cs"
    }
    val c = new C
    new c.In().r
  }
  inline def generic: String = {
    class C extends Gen[Int] with GM[Int] {
      class In { class Deep { def r: String = C.super.h(2) } }
      override def h(x: Int): String = "C"
    }
    val c = new C
    val i = new c.In()
    new i.Deep().r
  }
  inline def ofTrait: String = {
    trait T extends Base { override def f(x: Int): String = "T" + super.f(x) }
    class C extends Base with M1 with T
    new C().f(1)
  }
}
"#;
    let code = r#"object Use {
  def main(args: Array[String]): Unit = println(List(Lib.stacked, Lib.generic, Lib.ofTrait).mkString("; "))
}
"#;
    let expected = "M2M1Base2 BaseSs M1Base4; GMGen2; TM1Base1\n";
    compiles_and_prints("samerun-inlined-super", &[("Lib.scala", lib), ("Use.scala", code)], expected);
}

/// The type member of a local value with a refined type is its alias in a quote, also as the
/// argument of an inline method from the class path (#1342).
#[test]
fn quotes_see_the_alias_of_a_type_member_of_a_local_value() {
    let lib = r#"package lib
import scala.quoted.*
trait Box {
  type A
  given tA: Type[A]
}
object Lib { inline def listOf[T](using Quotes): String = Type.show[List[T]] }
"#;
    let mac = r#"package mac
import lib.*
import scala.quoted.*
object Macros {
  def pathImpl(using Quotes): Expr[String] = {
    val b = new Box { type A = Char; given tA: Type[A] = Type.of[Char] }
    import b.given
    Expr(Type.show[List[b.A]] + Lib.listOf[b.A])
  }
  inline def path: String = ${ pathImpl }
}
"#;
    let main = r#"package app
object Main { def main(args: Array[String]): Unit = println(mac.Macros.path) }
"#;
    let expected = "scala.collection.immutable.List[scala.Char]scala.collection.immutable.List[scala.Char]\n";
    let code = "object Use { def main(args: Array[String]): Unit = println(mac.Macros.path) }\n";
    let sources = [("Lib.scala", lib), ("Mac.scala", mac), ("Use.scala", code)];
    compiles_and_prints("samerunmacro-refined-box", &sources, expected);
    let dir = root().join("tmp/jvm-test/samerunmacro-refined-box-cp");
    let Some(out) = run_against_lib(&dir, lib, &[("Mac.scala", mac), ("Main.scala", main)]) else { return };
    assert_eq!(out, expected);
}

/// The tags of abstract types of a path (`b.A`, `box.A` of a field) are implicit values the path
/// has, which an import brings into scope: by name, renamed, by `given` and by a wildcard, in a
/// method, a class body and an inline method (#1342).
#[test]
fn quotes_find_the_tags_an_import_of_a_path_brings_into_scope() {
    let mac = r#"package lib
import scala.quoted.*
abstract class Tagged {
  type A
  given tA: Type[A] = make
  def make: Type[A]
  val a: Expr[A]
}
trait Two extends Tagged {
  type B
  implicit val tB: Type[B]
}
class Holder(val box: Tagged) {
  import box.given
  def term(using Quotes): Expr[String] = '{ val x: box.A = ${ box.a }; List[box.A](x).toString }
}
object Macros {
  def make(using Quotes): Two =
    new Two { type A = Char; type B = Int; def make = Type.of[Char]; implicit val tB: Type[B] = Type.of[Int]; val a: Expr[A] = Expr('c') }
  def termImpl(using Quotes): Expr[String] = new Holder(make).term
  inline def term: String = ${ termImpl }
  def bothImpl(using Quotes): Expr[String] = {
    val b = make
    import b.{tB as other, given}
    Expr(Type.show[Map[b.A, b.B]])
  }
  inline def both: String = ${ bothImpl }
  def wildImpl(using Quotes): Expr[String] = {
    val b = make
    import b.*
    import b.tA
    Expr(Type.show[Map[b.A, b.B]])
  }
  inline def wild: String = ${ wildImpl }
  inline def shown(b: Two)(using Quotes): String = {
    import b.given
    Type.show[Map[b.A, b.B]]
  }
  def inlinedImpl(using Quotes): Expr[String] = { val two = make; Expr(shown(two)) }
  inline def inlined: String = ${ inlinedImpl }
}
"#;
    let code = "object Use {
  def main(args: Array[String]): Unit =
    println(List(lib.Macros.both, lib.Macros.wild, lib.Macros.inlined, lib.Macros.term).mkString(\"\\n\"))
}
";
    let map = "scala.collection.immutable.Map[scala.Char, scala.Int]\n";
    prints_both_ways("samerunmacro-imported-tags", mac, code, &format!("{map}{map}{map}List(c)\n"));
}

/// A `given T` selector brings only the givens of type `T` into scope: the quote of an inline method
/// finds the `Type` one names and reports E202 for another, as dotty (#1342).
#[test]
fn given_selectors_import_only_the_tags_of_their_type() {
    let lib = r#"import scala.quoted.*
trait Other[T] {
  given tag: Type[T] = make
  given number: Int = 1
  def make: Type[T]
}
object Lib {
  def other[T](using t: Type[T]): Other[T] = new Other[T] { def make = t }
  inline def tagged[T](o: Other[T])(using Quotes): String = { import o.{given Type[T]}; Type.show[List[T]] }
  inline def numbered[T](o: Other[T])(using Quotes): String = { import o.{given Int}; Type.show[List[T]] }
}
"#;
    let mac = |method: &str| {
        format!(
            "import scala.quoted.*
object Macros {{
  def show[Z](t: Type[Z])(using Quotes): Expr[String] = Expr(Lib.{method}[Z](Lib.other[Z](using t)))
  def pathImpl[Z: Type](using Quotes): Expr[String] = show(summon[Type[Z]])
  inline def path[Z]: String = ${{ pathImpl[Z] }}
}}
"
        )
    };
    let code = "object Use { def main(args: Array[String]): Unit = println(Macros.path[Int]) }\n";
    let tagged = mac("tagged");
    let sources = [("Lib.scala", lib), ("Mac.scala", tagged.as_str()), ("Use.scala", code)];
    compiles_and_prints("samerunmacro-given-bound", &sources, "scala.collection.immutable.List[scala.Int]\n");
    let numbered = mac("numbered");
    let sources = [("Lib.scala", lib), ("Mac.scala", numbered.as_str())];
    let (_, run) = compile_sources("samerunmacro-given-other", &sources);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("Reference to Z within quotes requires a given scala.quoted.Type[Z]"),
        "{stderr}"
    );
}

/// A tag that is an abstract `given`, a method of the path, is no immutable path: dotty's E083
/// where the call's implicit argument is made (#1342).
#[test]
fn an_abstract_given_of_a_path_is_no_tag() {
    let mac = r#"import scala.quoted.*
trait Box {
  type A
  given tA: Type[A]
}
object Macros {
  def path(b: Box)(using Quotes): String = {
    import b.given
    Type.show[List[b.A]]
  }
}
"#;
    let (_, run) = compile_sources("samerunmacro-unstable-tag", &[("Mac.scala", mac)]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    let expected = "Mac.scala:9:24: (b.tA : => scala.quoted.Type[b.A]) is not a valid type witness, \
                    since it is not an immutable path";
    assert!(stderr.contains(expected), "{stderr}");
}

/// A type quote of an inline method takes the given `Type[T]` its class defines from a using
/// parameter, with the class in the run of its caller and on the class path (#1335).
#[test]
fn quotes_of_inline_methods_find_the_given_type_of_their_class() {
    let helper = r#"import scala.quoted.*
class Helper[T](using val tt: Type[T], val q: Quotes) {
  given Type[T] = tt
  inline def show: String = Type.show[List[T]]
}
"#;
    let mac = r#"import scala.quoted.*
object Macros {
  def helperImpl[T: Type](using Quotes): Expr[String] = Expr(new Helper[T].show)
  inline def helper[T]: String = ${ helperImpl[T] }
}
"#;
    let code = "object Use { def main(args: Array[String]): Unit = println(Macros.helper[String]) }\n";
    let sources = [("Lib.scala", helper), ("Mac.scala", mac), ("Use.scala", code)];
    let expected = "scala.collection.immutable.List[scala.Predef.String]\n";
    compiles_and_prints("samerunmacro-given-type", &sources, expected);
}

/// Methods of a quote's local class whose type parameters are bounded by the spliced type, or by
/// one that is, and those taking such a type parameter or type member of their class, are called by
/// the signature they were pickled with (#1332).
#[test]
fn methods_of_quoted_classes_bound_their_type_parameters_by_the_spliced_type() {
    let mac = r#"package lib
import scala.quoted.*
object Lib:
  inline def bounds[V](v: V): String = ${ boundsImpl[V]('v) }
  def boundsImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box {
        def up[T <: V](a: T): String = "up"
        def low[T >: V](a: T): String = "low"
        def chain[T <: V, U <: T](a: U, b: T): String = "chain"
        def many[T <: V](as: Array[T], n: Int): String = "many"
        def both[T <: V, W](a: T)(w: W): String = "both" + w
      }
      class Of[A <: V] {
        def of(a: A): String = "of"
        def within[B <: A](b: B, as: List[A]): String = "within"
      }
      trait Member { type M <: V; def member(m: M): String = "member" }
      class Has extends Member { type M = V }
      val b = new Box()
      List(b.up($v), b.low($v), b.chain[V, V]($v, $v), b.many[V](null, 1), b.both($v)(2),
        new Of[V].of($v), new Of[V].within[V]($v, Nil), (new Has).member($v)).mkString(" ")
    }
"#;
    let code = "object Use:
  def main(args: Array[String]): Unit =
    println(lib.Lib.bounds(\"s\"))
    println(lib.Lib.bounds(5))
    println(lib.Lib.bounds((1, \"x\")))
    println(lib.Lib.bounds(Array(1)))
";
    prints_both_ways(
        "samerunmacro-bounded",
        mac,
        code,
        &"up low chain many both2 of within member\n".repeat(4),
    );
}

const POSITION_MACROS: &str = "import scala.annotation.{MacroAnnotation, experimental}
import scala.quoted.*
object N {
  def show(using q: Quotes)(s: q.reflect.Symbol): String =
    s.name + s.pos.map(p => s\"@${p.sourceFile.name}:${p.startLine}:${p.startColumn}-${p.endColumn}\").getOrElse(\"@none\")
  def impl[T: Type](using q: Quotes): Expr[String] =
    import q.reflect.*
    report.warning(\"sym\", TypeRepr.of[T].typeSymbol.pos.get)
    report.warning(\"owner\", Symbol.spliceOwner.pos.get)
    Expr(\"ok\")
  inline def where[T]: String = ${ impl[T] }
  def ownersImpl(using q: Quotes): Expr[String] =
    val owners = Iterator.iterate(q.reflect.Symbol.spliceOwner.owner)(_.owner).takeWhile(s => !s.isPackageDef)
    Expr(owners.map(show(_)).mkString(\" \"))
  inline def owners: String = ${ ownersImpl }
  transparent inline def ownersT: String = ${ ownersImpl }
  def partsImpl[T: Type](using q: Quotes): Expr[String] =
    import q.reflect.*
    val c = TypeRepr.of[T].typeSymbol
    val members = c.declarations.sortBy(_.name)
    val params = members.flatMap(m => if m.isDefDef then m.paramSymss.flatten else Nil)
    Expr((List(c, c.companionClass, c.companionModule) ++ members ++ params).map(show(_)).mkString(\" \"))
  inline def parts[T]: String = ${ partsImpl[T] }
  def refsImpl(x: Expr[Any])(using q: Quotes): Expr[String] =
    import q.reflect.*
    val found = List.newBuilder[String]
    new TreeTraverser {
      override def traverseTree(t: Tree)(o: Symbol): Unit =
        t match { case i: Ident => found += show(i.symbol); case s: Select => found += show(s.symbol); case _ => }
        super.traverseTree(t)(o)
    }.traverseTree(x.asTerm)(Symbol.spliceOwner)
    Expr(found.result().mkString(\" \"))
  inline def refs(inline x: Any): String = ${ refsImpl('x) }
  def madeImpl(using q: Quotes): Expr[String] =
    import q.reflect.*
    val made = Symbol.newVal(Symbol.spliceOwner, \"v\", TypeRepr.of[Int], Flags.EmptyFlags, Symbol.noSymbol)
    val quoted = '{ val quoted = 1; quoted + 1 }.asTerm match
      case Inlined(_, _, Block(defs, _)) => defs.map(_.symbol)
      case Block(defs, _) => defs.map(_.symbol)
    Expr((made :: quoted).map(show(_)).mkString(\" \"))
  inline def made: String = ${ madeImpl }
}
@experimental
class at extends MacroAnnotation:
  def transform(using Quotes)(tree: quotes.reflect.Definition, companion: Option[quotes.reflect.Definition]) =
    import quotes.reflect.*
    report.warning(N.show(tree.symbol) + \" \" + N.show(Symbol.spliceOwner))
    tree :: companion.toList
";

/// `Symbol.pos` of a class of the calling file and of `Symbol.spliceOwner`, where a macro warns:
/// at the outermost inline call, as dotty's (#1336).
#[test]
fn macros_warn_at_the_definitions_of_the_calling_file() {
    let use_ = "class Here
object Use {
  def f: String = N.where[Here]
  def main(args: Array[String]): Unit = println(f)
}
";
    let sources = [("U.scala", POSITION_MACROS), ("Use.scala", use_)];
    let (dir, run) = compile_sources("samerunmacro-symbol-pos", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    for at in ["Use.scala:3:25: sym", "Use.scala:3:25: owner"] {
        assert!(stderr.contains(at), "{stderr}");
    }
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "ok\n");
    }
}

/// `Symbol.pos` is the empty position at a symbol's name, for the definitions of the calling file
/// and of a file compiled before it, locals, parameters, pattern variables, synthetic members and
/// constructor proxies, also while typing and in a macro annotation; at the start of the file for
/// library symbols and those a macro makes: dotty's output (#1336).
#[test]
fn symbol_positions_are_those_of_the_names_as_dotty() {
    let use_ = "// \u{e9}
import scala.annotation.experimental
@experimental
object Use {
  case class Cc[A](\u{e9}: A)
  val lam = Some(1).map { x => N.owners }
  lazy val typed = { def loc = N.ownersT; loc }
  class In { val anon = new Object { override def toString = N.ownersT } }
  println(\"body \" + N.owners)
  @at def meth = 1
  def main(args: Array[String]): Unit =
    val local = List(1, 2)
    println(lam.get)
    println(typed)
    println(new In().anon)
    println(N.parts[Cc[Int]])
    println(N.parts[Other])
    println(local match { case hd :: (tl @ (_ :: _)) => N.refs((local.size, hd, tl)); case _ => \"\" })
    println(N.made)
}
";
    let other = "\nclass Other(val o: Int) { def e(s: Int): Int = s }\n";
    let sources = [("U.scala", POSITION_MACROS), ("Use.scala", use_), ("Other.scala", other)];
    let (dir, run) = compile_sources("samerunmacro-symbol-positions", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    assert!(stderr.contains("Use.scala:10:10: meth@Use.scala:9:10-10 Use$@Use.scala:3:7-7"), "{stderr}");
    let expected = "\
body <local Use$>@Use.scala:0:0-0 Use$@Use.scala:3:7-7\n\
$anonfun@Use.scala:5:28-28 lam@Use.scala:5:6-6 Use$@Use.scala:3:7-7\n\
loc@Use.scala:6:25-25 typed@Use.scala:6:11-11 Use$@Use.scala:3:7-7\n\
toString@Use.scala:7:50-50 $anon@Use.scala:7:24-24 anon@Use.scala:7:17-17 \
In@Use.scala:7:8-8 Use$@Use.scala:3:7-7\n\
Cc@Use.scala:4:13-13 Cc$@Use.scala:4:13-13 Cc@Use.scala:4:13-13 <init>@Use.scala:4:15-15 \
A@Use.scala:4:16-16 _1@Use.scala:4:22-22 canEqual@Use.scala:4:13-13 copy@Use.scala:4:2-2 \
copy$default$1@Use.scala:4:23-23 equals@Use.scala:4:13-13 hashCode@Use.scala:4:13-13 \
productArity@Use.scala:4:13-13 productElement@Use.scala:4:13-13 \
productElementName@Use.scala:4:13-13 productPrefix@Use.scala:4:13-13 \
toString@Use.scala:4:13-13 \u{e9}@Use.scala:4:19-19 A@Use.scala:4:16-16 \
\u{e9}@Use.scala:4:19-19 that@Use.scala:4:13-13 A@Use.scala:4:16-16 \
\u{e9}@Use.scala:4:19-19 A@Use.scala:4:16-16 x$0@Use.scala:4:13-13 n@Use.scala:4:13-13 \
n@Use.scala:4:13-13\n\
Other@Other.scala:1:6-6 Other$@Other.scala:1:6-6 Other@Other.scala:1:6-6 \
<init>@Other.scala:1:11-11 e@Other.scala:1:30-30 o@Other.scala:1:16-16 \
o@Other.scala:1:16-16 s@Other.scala:1:32-32\n\
apply@Tuple3.scala:0:0-0 Tuple3@Tuple3.scala:0:0-0 size@Seq.scala:0:0-0 \
local@Use.scala:11:8-8 hd@Use.scala:17:31-31 tl@Use.scala:17:38-38\n\
v@Use.scala:0:0-0 quoted@U.scala:36:24-24\n";
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, expected);
    }
}

/// Symbols of class files and packages have no `Symbol.pos`, as in dotty (#1336).
#[test]
fn symbols_of_class_files_have_no_position() {
    let use_ = "object Use {
  def main(args: Array[String]): Unit =
    println(N.refs((\"a\".length, java.lang.Math.max(1, 2), List(1).size)))
}
";
    let sources = [("U.scala", POSITION_MACROS), ("Use.scala", use_)];
    let expected = "apply@Tuple3.scala:0:0-0 Tuple3@Tuple3.scala:0:0-0 length@none max@none Math@none \
lang@none java@none size@Seq.scala:0:0-0 apply@Factory.scala:0:0-0 List@package.scala:0:0-0\n";
    compiles_and_prints("samerunmacro-class-file-pos", &sources, expected);
}

const COPY_MACROS: &str = "import scala.quoted.*
object Rec {
  def record[T](value: T, anchor: Int): T = { println(s\"$anchor: $value\"); value }
  def id(i: Int): Int = i + 1
  def two(a: Int, b: Int): Int = a * 10 + b
  def fun(using q: Quotes)(x: Expr[Any]): q.reflect.Term =
    import q.reflect.*
    x.asTerm match
      case Inlined(_, _, Apply(f, _)) => f
      case Apply(f, _) => f
  def copiesImpl(x: Expr[Int])(using q: Quotes): Expr[Int] =
    import q.reflect.*
    val arg = x.asTerm.underlyingArgument
    val a = Apply.copy(arg)(fun('{ Rec.id(0) }), List(arg))
    val b = Typed.copy(a)(a, TypeTree.of[Int])
    val c = Block.copy(b)(Nil, b)
    val d = If.copy(c)(Literal(BooleanConstant(true)), c, arg)
    val e = Block.copy(c)(List(arg, arg), d)
    report.warning(List(a, b, c, d, e).map(t => s\"${t.pos.startLine}:${t.pos.startColumn}-${t.pos.endColumn}\").mkString(\" \"))
    e.asExprOf[Int]
  inline def copies(inline x: Int): Int = ${ copiesImpl('x) }
  def growImpl(x: Expr[Int])(using q: Quotes): Expr[Int] =
    import q.reflect.*
    x.asTerm.underlyingArgument match
      case a @ Apply(_, List(arg)) => Apply.copy(a)(fun('{ Rec.two(1, 2) }), List(arg, arg)).asExprOf[Int]
  inline def grow(inline x: Int): Int = ${ growImpl('x) }
  def recImpl(x: Expr[Any])(using q: Quotes): Expr[Any] =
    import q.reflect.*
    val rec = fun('{ Rec.record[Int](1, 2) }) match { case TypeApply(f, _) => f }
    x.asTerm.underlyingArgument match
      case t @ Apply(f, Nil) =>
        val recorded = Apply.copy(f)(rec.appliedToType(f.tpe), List(f, Literal(IntConstant(7))))
        Apply.copy(t)(recorded, Nil).asExpr
  inline def rec(inline x: Any): Any = ${ recImpl('x) }
  def show(a: Any): String = a.toString
  def later[T](a: => T): T = a
  def uncalledImpl(x: Expr[Any])(using q: Quotes): Expr[Any] =
    import q.reflect.*
    val f = x.asTerm.underlyingArgument match { case Apply(f, Nil) => f }
    Apply(fun('{ Rec.show(1) }), List(f)).asExpr
  inline def uncalled(inline x: Any): Any = ${ uncalledImpl('x) }
  def uncalledLaterImpl(x: Expr[Any])(using q: Quotes): Expr[Any] =
    import q.reflect.*
    val f = x.asTerm.underlyingArgument match { case Apply(f, Nil) => f }
    Apply(fun('{ Rec.later[Any](1) }), List(f)).asExpr
  inline def uncalledLater(inline x: Any): Any = ${ uncalledLaterImpl('x) }
  def matchImpl(x: Expr[Any])(using q: Quotes): Expr[Any] =
    import q.reflect.*
    Match.copy(x.asTerm.underlyingArgument)(Literal(IntConstant(1)), Nil).asExpr
  inline def matched(inline x: Any): Any = ${ matchImpl('x) }
}
class S { def m(): String = { println(\"m\"); \"s\" }; def i(): Int = 5 }
";

/// `X.copy(original)` of a tree of another kind or with another number of arguments makes an `X`
/// in its place; a method `f` of `f()` passed as an argument is called, as verify's `assert`
/// records it: dotty's output (#1307).
#[test]
fn copies_of_other_trees_and_recorded_methods_run_as_in_dotty() {
    let use_ = "object Use {
  def main(args: Array[String]): Unit = {
    val n = 4
    println(Rec.copies(n + 1))
    println(Rec.grow(Rec.id(3)))
    val s = new S
    println(Rec.rec(new java.util.Date(0L).getTime()))
    println(Rec.rec(s.m()))
    println(Rec.rec(s.i()))
  }
}
";
    let sources = [("U.scala", COPY_MACROS), ("Use.scala", use_)];
    let (dir, run) = compile_sources("samerunmacro-copies", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    assert!(stderr.contains("Use.scala:4:22: 3:23-28 3:23-28 3:23-28 3:23-28 3:23-28"), "{stderr}");
    if let Some(out) = run_use(&dir) {
        assert_eq!(out, "6\n33\n7: 0\n0\nm\n7: s\ns\n7: 5\n5\n");
    }
}

/// `TypeRef.translucentSuperType` is the right-hand side of an opaque type or alias and the upper
/// bound of an abstract type, seen from its prefix, a type lambda for one with parameters:
/// dotty's output (#1356).
#[test]
fn translucent_super_types_are_the_right_hand_sides_as_dotty() {
    let mac = r#"import scala.quoted.*
object Macro {
  inline def of[T <: AnyKind]: String = ${ impl[T] }
  def impl[T <: AnyKind: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val r = TypeRepr.of[T] match
      case t: TypeRef => s"${t.isOpaqueAlias} ${t.translucentSuperType.show} ${t.translucentSuperType.dealias.show}"
      case AppliedType(t: TypeRef, args) =>
        val u = t.translucentSuperType
        s"applied ${u.show} ${u.appliedTo(args).show}"
      case t => "other " + t.show
    Expr(r)
  }
}
"#;
    let use_ = r#"case class Point(x: Int, y: Int)
opaque type Location = Point
opaque type Bounded <: Any = Location
opaque type Box[T] = List[T]
opaque type Pair[A, B] <: (A, B) = (A, B)
type AlAl = Al
type Al = List[Int]
type Lam[X] = Option[X]
class Outer[A] {
  opaque type M = List[A]
  type Abs <: Seq[A]
  type Alias = Map[A, M]
}
trait Tr { self => opaque type P = self.type }
object Impl extends Tr
object Use {
  val o = new Outer[Int]
  def main(args: Array[String]): Unit = {
    println(Macro.of[Location])
    println(Macro.of[Bounded])
    println(Macro.of[Box[Int]])
    println(Macro.of[Pair[Int, String]])
    println(Macro.of[AlAl])
    println(Macro.of[o.M])
    println(Macro.of[o.Abs])
    println(Macro.of[o.Alias])
    println(Macro.of[Outer[String]#M])
    println(Macro.of[Impl.P])
    println(Macro.of[IArray[Int]])
    println(Macro.of[Box])
    println(Macro.of[Lam])
  }
}
"#;
    let expected = "true Point Point
true Use$package.Location Use$package.Location
applied [T >: scala.Nothing <: scala.Any] =>> scala.collection.immutable.List[T] scala.collection.immutable.List[scala.Int]
applied [A >: scala.Nothing <: scala.Any, B >: scala.Nothing <: scala.Any] =>> scala.Tuple2[A, B] scala.Tuple2[scala.Int, scala.Predef.String]
false Use$package.Al scala.collection.immutable.List[scala.Int]
true scala.collection.immutable.List[scala.Int] scala.collection.immutable.List[scala.Int]
false scala.collection.immutable.Seq[scala.Int] scala.collection.immutable.Seq[scala.Int]
false scala.collection.immutable.Map[scala.Int, Use.o.M] scala.collection.immutable.Map[scala.Int, Use.o.M]
true scala.collection.immutable.List[scala.Predef.String] scala.collection.immutable.List[scala.Predef.String]
true Impl Impl
applied [T >: scala.Nothing <: scala.Any] =>> scala.Array[_ >: scala.Nothing <: T] scala.Array[_ >: scala.Nothing <: scala.Int]
true [T >: scala.Nothing <: scala.Any] =>> scala.collection.immutable.List[T] [T >: scala.Nothing <: scala.Any] =>> scala.collection.immutable.List[T]
false [X >: scala.Nothing <: scala.Any] =>> scala.Option[X] [X >: scala.Nothing <: scala.Any] =>> scala.Option[X]
";
    compiles_and_prints("samerunmacro-translucent", &[("Macro.scala", mac), ("Use.scala", use_)], expected);
}

/// `TypeRef.translucentSuperType` of types read from a library names the classes behind Scala's
/// aliases, as `scala.collection.immutable.List` for `List`: dotty's output (#1356).
#[test]
fn translucent_super_types_of_a_library_are_the_right_hand_sides_as_dotty() {
    let lib = r#"package lib
import scala.quoted.*
object Macro {
  inline def of[T <: AnyKind]: String = ${ impl[T] }
  def impl[T <: AnyKind: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = TypeRepr.of[T] match { case AppliedType(t, _) => t; case t => t }
    val under = t.asInstanceOf[TypeRef].translucentSuperType
    val body = under match { case TypeLambda(_, _, body) => body; case t => t }
    val isList = body match { case AppliedType(c, _) => c.typeSymbol == TypeRepr.of[List].typeSymbol; case _ => false }
    Expr(s"${under.show} $isList")
  }
}
object Types {
  opaque type Id = Long
  opaque type Ids = List[Id]
  opaque type Lam = [X] =>> List[X]
  opaque type Table[K] <: Map[K, Id] = Map[K, Id]
  type Alias = List[Int]
  type Upper <: List[Int]
}
"#;
    let main = "package app
import lib.{Macro, Types}
object Main {
  def main(args: Array[String]): Unit = {
    println(Macro.of[Types.Id])
    println(Macro.of[Types.Ids])
    println(Macro.of[Types.Lam])
    println(Macro.of[Types.Table[String]])
    println(Macro.of[Types.Alias])
    println(Macro.of[Types.Upper])
  }
}
";
    let expected = "scala.Long false
scala.collection.immutable.List[lib.Types.Id] true
[X >: scala.Nothing <: scala.Any] =>> scala.collection.immutable.List[X] true
[K >: scala.Nothing <: scala.Any] =>> scala.collection.immutable.Map[K, lib.Types.Id] false
scala.collection.immutable.List[scala.Int] true
scala.collection.immutable.List[scala.Int] true
";
    let dir = root().join("tmp/jvm-test/samerunmacro-translucent-library");
    if let Some(out) = run_against_lib(&dir, lib, &[("Main.scala", main)]) {
        assert_eq!(out, expected);
    }
}

/// Types written with the prefix `_root_` compare as without it: dotty's output (#1358).
#[test]
fn types_written_with_the_root_package_compare_as_dotty() {
    let mac = r#"import scala.quoted.*
object Macro {
  inline def kinds[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = TypeRepr.of[T]
    val checks = List(t <:< TypeRepr.of[Iterable[?]], t <:< TypeRepr.of[java.lang.Enum[?]], t =:= TypeRepr.of[String])
    Expr(checks.mkString("", " ", " ") + Type.show[T])
  }
  inline def same[A, B]: String = ${ sameImpl[A, B] }
  def sameImpl[A: Type, B: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val (a, b) = (TypeRepr.of[A], TypeRepr.of[B])
    Expr(s"${a =:= b} ${a <:< b} ${b <:< a} ${a == b} ${a.typeSymbol == b.typeSymbol}")
  }
}
"#;
    let use_ = r#"package p {
  class D
  object In { class E; type A = _root_.p.D }
}
object Use {
  def main(args: Array[String]): Unit = {
    println(Macro.kinds[_root_.scala.collection.concurrent.TrieMap[String, Int]])
    println(Macro.kinds[_root_.java.lang.String])
    println(Macro.kinds[_root_.java.time.DayOfWeek])
    println(Macro.kinds[_root_.p.D])
    println(Macro.kinds[List[_root_.p.D]])
    println(Macro.same[_root_.p.D, p.D])
    println(Macro.same[_root_.p.D, p.In.E])
    println(Macro.same[_root_.p.In.A, p.D])
    println(Macro.same[_root_.java.util.Date, java.util.Date])
    println(Macro.same[_root_.java.util.Date, _root_.java.time.Instant])
  }
}
"#;
    let expected =
        "true false false _root_.scala.collection.concurrent.TrieMap[scala.Predef.String, scala.Int]
false false true _root_.java.lang.String
false true false _root_.java.time.DayOfWeek
false false false _root_.p.D
true false false scala.collection.immutable.List[_root_.p.D]
true true true false true
false false false false false
true true true false false
true true true false true
false false false false false
";
    compiles_and_prints("samerunmacro-root-path", &[("Macro.scala", mac), ("Use.scala", use_)], expected);
}

const EXPANSION_POSITION_MACROS: &str = r#"import scala.quoted.*
object Macro {
  inline def bad[T]: Int = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[Int] = {
    import quotes.reflect.*
    report.errorAndAbort("no codec", Position.ofMacroExpansion)
  }
  inline def err[T](x: T): Int = ${ errImpl[T]('x) }
  def errImpl[T: Type](x: Expr[T])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    report.error("first", Position.ofMacroExpansion)
    report.error("second")
    report.error("third", x)
    '{ 1 }
  }
  transparent inline def tbad[T]: Any = ${ tbadImpl[T] }
  def tbadImpl[T: Type](using Quotes): Expr[Any] = {
    import quotes.reflect.*
    report.errorAndAbort("no transparent", Position.ofMacroExpansion)
  }
  inline def warn(x: Int): Int = ${ warnImpl('x) }
  def warnImpl(x: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    report.warning("careful", Position.ofMacroExpansion)
    x
  }
  inline def where: String = ${ whereImpl }
  def whereImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val p = Position.ofMacroExpansion
    report.errorAndAbort(List(p.start, p.end, p.startLine, p.startColumn, p.endLine, p.endColumn, p.sourceCode,
      p.sourceFile.path, p.sourceFile.name, p.sourceFile.content).mkString("|"), p)
  }
  inline def part: Int = ${ partImpl }
  def partImpl(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val p = Position.ofMacroExpansion
    report.errorAndAbort("part", Position(p.sourceFile, p.start + 2, p.end))
  }
  inline def nested: Int = bad[Int]
}
"#;

/// The errors macros report at `Position.ofMacroExpansion` in the code of `typeCheckErrors`, in
/// its source `tasty-reflect`, and the answers of `typeChecks`: dotty's output (#1355).
#[test]
fn macro_errors_at_the_expansion_are_listed_by_type_check_errors() {
    let use_ = r#"import scala.compiletime.testing.*
object Use {
  inline def show(inline code: String): Unit = {
    println(typeCheckErrors(code).map(e => (e.message, e.lineContent, e.column, e.kind)))
    println(typeChecks(code))
  }
  def main(args: Array[String]): Unit = {
    println(typeCheckErrors("Macro.bad[Int]").map(e => (e.message, e.lineContent, e.column, e.kind)))
    println(typeChecks("Macro.bad[Int]"))
    println(typeCheckErrors("val a = 1\n  val é = Macro.bad[Int]\n").map(e => (e.message, e.lineContent, e.column)))
    println(typeCheckErrors("Macro.err[Int](1 + 2)").map(e => (e.message, e.column)))
    println(typeCheckErrors("Macro.tbad[Int]").map(e => (e.message, e.column)))
    println(typeChecks("Macro.tbad[Int]"))
    println(typeCheckErrors("Macro.warn(3)").map(e => (e.message, e.column)))
    println(typeChecks("Macro.warn(3)"))
    println(typeCheckErrors("val 𝒳 = 1;\nMacro.where").map(e => (e.message, e.column)))
    println(typeCheckErrors("Macro.part").map(e => (e.message, e.column)))
    println(typeCheckErrors("Macro.nested").map(e => (e.message, e.column)))
    println(typeCheckErrors("{ val x = Macro.bad[Int]; Macro.bad[String] }").map(e => (e.message, e.column)))
    show("Macro.bad[Int]")
    show("val x: Int = 1; Macro.nested")
  }
}
"#;
    let expected = r#"List((no codec,Macro.bad[Int],9,Typer))
false
List((no codec,  val é = Macro.bad[Int],19))
List((third,15), (second,14), (first,14))
List((no transparent,10))
false
List()
true
List((12|23|1|0|1|11|Some(Macro.where)|tasty-reflect|tasty-reflect|Some(val 𝒳 = 1;
Macro.where),6))
List((part,2))
List((no codec,6))
List((no codec,35), (no codec,19))
List((no codec,    show("Macro.bad[Int]"),8,Typer))
false
List((no codec,    show("val x: Int = 1; Macro.nested"),8,Typer))
false
"#;
    let sources = [("Macro.scala", EXPANSION_POSITION_MACROS), ("Use.scala", use_)];
    compiles_and_prints("samerunmacro-expansion-pos", &sources, expected);
}

/// `Position.ofMacroExpansion` in code checked by `typeChecks` in the code of another one, whose
/// source is not known, is refused at each depth (#1355).
#[test]
fn expansion_positions_in_nested_checked_code_are_refused() {
    let twice = r#"typeChecks(\"Macro.where\")"#;
    let thrice = r#"typeChecks(\"typeChecks(\\\"Macro.where\\\")\")"#;
    for (i, code) in [twice, thrice].into_iter().enumerate() {
        let use_ = format!(
            "import scala.compiletime.testing.*\nobject Use {{\n  def main(args: Array[String]): Unit = println(typeChecks(\"{code}\"))\n}}\n"
        );
        let sources = [("Macro.scala", EXPANSION_POSITION_MACROS), ("Use.scala", use_.as_str())];
        let (_, run) = compile_sources(&format!("samerunmacro-nested-checked-{i}"), &sources);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{code} is accepted");
        assert!(stderr.contains("a position outside the sources of the unit"), "{code}: {stderr}");
    }
}

/// An error a macro reports at a quote of its own, in code of `typeChecks`, makes it `false`, and
/// `typeCheckErrors`, which would list it with a line of the macro's source, is refused: never
/// listed at that offset of the code (#1355).
#[test]
fn errors_at_a_quote_of_the_macro_are_not_listed_in_the_checked_code() {
    let mac = r#"import scala.quoted.*
object Helper { def target(x: Int): Int = x }
object Macro {
  inline def atTree: Int = ${ atTreeImpl }
  def atTreeImpl(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val q = '{ Helper.target(1) }
    report.error("in quote", q)
    q
  }
  inline def atPos: Int = ${ atPosImpl }
  transparent inline def transparentAtPos: Int = ${ atPosImpl }
  def atPosImpl(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val q = '{ Helper.target(1) }
    report.error("in quote", q.asTerm.pos)
    q
  }
}
"#;
    let long = format!("val {} = 1; ", "a".repeat(mac.len()));
    let methods = ["atTree", "atPos", "transparentAtPos"];
    let program = |calls: &str| {
        format!(
            "import scala.compiletime.testing.*
object Use {{
  inline def shown(inline code: String): Unit = println(typeChecks(code))
  inline def listed(inline code: String): Unit = println(typeCheckErrors(code).map(_.column))
  def main(args: Array[String]): Unit = {{ {calls} }}
}}
"
        )
    };

    let checks: Vec<_> = methods.iter().map(|m| format!("shown(\"{long}Macro.{m}\")")).collect();
    let use_ = program(&checks.join("; "));
    let sources = [("Macro.scala", mac), ("Use.scala", use_.as_str())];
    compiles_and_prints("samerunmacro-checked-quote", &sources, "false\nfalse\nfalse\n");

    for m in methods {
        for listed in ["println(typeCheckErrors(CODE).map(_.column))", "listed(CODE)"] {
            let use_ = program(&listed.replace("CODE", &format!("\"{long}Macro.{m}\"")));
            let sources = [("Macro.scala", mac), ("Use.scala", use_.as_str())];
            let (_, run) = compile_sources("samerunmacro-checked-quote-listed", &sources);
            let stderr = String::from_utf8_lossy(&run.stderr);
            assert!(!run.status.success(), "{m} is accepted");
            assert!(stderr.contains("does not support typeCheckErrors of"), "{m}: {stderr}");
        }
    }
}

/// An error or warning at `Position.ofMacroExpansion` is shown at the point of the call, as an
/// `Expr`'s is, one at a position the macro made at its start: dotty's columns (#1355).
#[test]
fn macro_reports_at_the_expansion_are_shown_at_its_point() {
    let use_ = "object Use {
  def main(args: Array[String]): Unit = {
    println(Macro.bad[Int])
    println(Macro.err(args.length + 2))
    println(Macro.warn(1 + 2))
    println(Macro.part)
  }
}
";
    let sources = [("Macro.scala", EXPANSION_POSITION_MACROS), ("Use.scala", use_)];
    let (_, run) = compile_sources("samerunmacro-expansion-point", &sources);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let shown = ["3:21: no codec", "4:21: first", "5:22: careful", "6:14: part"];
    assert!(shown.iter().all(|s| stderr.contains(&format!("Use.scala:{s}"))), "{stderr}");
}

/// `Class.getField("MODULE$")` in a macro implementation gives an object of the library or of the
/// compiled program, another field `NoSuchFieldException`: the JVM's output (#1357).
#[test]
fn macros_reach_objects_by_their_module_field() {
    let mac = r#"import scala.quoted.*
trait Named { def label: String }
object Lib extends Named {
  def label = "lib"
  object Nested extends Named { def label = "nested" }
}
class Plain { val x = 1; var y = 2 }
object Macro {
  inline def run: String = ${ impl }
  def tried(f: => Any): String =
    try String.valueOf(f)
    catch { case e: Throwable => e.getClass.getName + ": " + e.getMessage }
  def impl(using Quotes): Expr[String] = {
    val f = Class.forName("scala.Predef$").getField("MODULE$")
    val g = Class.forName("Lib$").getField("MODULE$")
    Expr(List(
      f.getName,
      tried(f.get(null) eq Predef),
      tried(g.get("ignored") eq Lib),
      tried(Class.forName("Lib$Nested$").getField("MODULE$").get(null).asInstanceOf[Named].label),
      tried(f.getType),
      tried(f.getDeclaringClass),
      tried(f),
      tried(f.getModifiers),
      tried(f == Class.forName("scala.Predef$").getField("MODULE$")),
      tried(f == g),
      tried(Class.forName("scala.Predef$").getField("nope")),
      tried(classOf[Plain].getField("x")),
      tried(classOf[Plain].getField("MODULE$")),
      tried(classOf[Named].getField("MODULE$")),
      tried(classOf[Array[Int]].getField("length")),
      tried(classOf[Int].getField("x")),
      tried(Class.forName("Lib$").getField(null))
    ).mkString("\n"))
  }
}
"#;
    let use_ = "object Use { def main(args: Array[String]): Unit = println(Macro.run) }\n";
    let expected = "MODULE$
true
true
nested
class scala.Predef$
class scala.Predef$
public static final scala.Predef$ scala.Predef$.MODULE$
25
true
false
java.lang.NoSuchFieldException: nope
java.lang.NoSuchFieldException: x
java.lang.NoSuchFieldException: MODULE$
java.lang.NoSuchFieldException: MODULE$
java.lang.NoSuchFieldException: length
java.lang.NoSuchFieldException: x
java.lang.NullPointerException: null
";
    compiles_and_prints("samerunmacro-module-field", &[("Macro.scala", mac), ("Use.scala", use_)], expected);
}

/// A field that the JVM's class may have is refused, also in a `try` of the macro: of a JDK class,
/// of a Java class of Scala's library, an object in an object, a `@static` value (#1357).
#[test]
fn fields_the_jvm_classes_may_have_are_refused_by_name() {
    let cases = [
        ("java.lang.Integer", "MAX_VALUE"),
        ("scala.runtime.IntRef", "elem"),
        ("scala.runtime.BoxedUnit", "UNIT"),
        ("Holder$", "Nested"),
        ("Static", "value"),
    ];
    for (i, (class, field)) in cases.into_iter().enumerate() {
        let mac = format!(
            r#"import scala.quoted.*
import scala.annotation.static
object Holder {{ object Nested }}
class Static
object Static {{ @static val value = 5 }}
object Macro {{
  inline def run: String = ${{ impl }}
  def impl(using Quotes): Expr[String] =
    Expr(scala.util.Try(Class.forName("{class}").getField("{field}").getName).getOrElse("none"))
}}
"#
        );
        let use_ = "object Use { def main(args: Array[String]): Unit = println(Macro.run) }\n";
        let sources = [("Macro.scala", mac.as_str()), ("Use.scala", use_)];
        let (_, run) = compile_sources(&format!("samerunmacro-refused-field-{i}"), &sources);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{class}.{field}: {stderr}");
        assert!(stderr.contains(&format!("Class.getField of {class}.{field}")), "{stderr}");
    }
}

/// `Symbol.paramSymss` of a method made by `Symbol.newMethod` gives the parameters its `DefDef`
/// has, the same on each call: dotty's output (#1361).
#[test]
fn made_methods_have_the_parameters_of_their_definition() {
    let mac = r#"import scala.quoted.*
object Macro {
  inline def params: String = ${ impl }
  inline def call: Int = ${ callImpl }
  inline def poly: String = ${ polyImpl }
  def impl(using q: Quotes): Expr[String] =
    import q.reflect.*
    val (int, str) = (TypeRepr.of[Int], TypeRepr.of[String])
    def names(m: Symbol): String = m.paramSymss.map(_.map(p =>
      s"${p.name}:${p.isType}:${p.isValDef}:${p.owner == m}:${p.flags.is(Flags.Param)}:${p.flags.is(Flags.Synthetic)}")).toString
    def made(tpe: TypeRepr): Symbol = Symbol.newMethod(Symbol.spliceOwner, "m", tpe)
    val poly = made(PolyType(List("A", "B"))(_ => List(TypeBounds.empty, TypeBounds.upper(str)),
      t => MethodType(List("x"))(_ => List(t.param(0)), _ => t.param(1))))
    val all = List(
      made(MethodType(List("p"))(_ => List(int), _ => int)),
      made(MethodType(List("a", "b"))(_ => List(int, str), _ => MethodType(List("c"))(_ => List(str), _ => int))),
      made(MethodType(Nil)(_ => Nil, _ => int)),
      made(ByNameType(int)),
      poly,
      made(MethodType(MethodTypeKind.Contextual)(List("p"))(_ => List(int), _ => int)))
    val same = all.map(m => m.paramSymss == m.paramSymss)
    val types = poly.paramSymss.flatten.map(p => if p.isType then p.name else p.termRef.widen.show)
    Expr((all.map(names) ++ List(same.toString, types.toString)).mkString("\n"))
  def callImpl(using q: Quotes): Expr[Int] =
    import q.reflect.*
    val int = TypeRepr.of[Int]
    val m = Symbol.newMethod(Symbol.spliceOwner, "add",
      MethodType(List("a", "b"))(_ => List(int, int), _ => MethodType(List("c"))(_ => List(int), _ => int)))
    val before = m.paramSymss
    val body = before.flatten.map(p => Ref(p).asExprOf[Int]).reduce((x, y) => '{ $x * 10 + $y })
    var seen = ""
    val d = DefDef(m, { argss =>
      seen += argss.map(_.map(_.symbol)) == before
      Some(body.asTerm.changeOwner(m))
    })
    seen += " " + (d.symbol.paramSymss == before)
    seen += " " + (d.paramss.map(_.params.map(_.symbol)) == before)
    val c = Ref(m).appliedToArgss(List(List(Literal(IntConstant(1)), Literal(IntConstant(2))), List(Literal(IntConstant(3)))))
    Block(List(d, '{ println(${ Expr(seen) }) }.asTerm), c).asExprOf[Int]
  def polyImpl(using q: Quotes): Expr[String] =
    import q.reflect.*
    val m = Symbol.newMethod(Symbol.spliceOwner, "id",
      PolyType(List("A"))(_ => List(TypeBounds.empty), t => MethodType(List("x"))(_ => List(t.param(0)), _ => t.param(0))))
    val List(List(a), List(x)) = m.paramSymss: @unchecked
    val d = DefDef(m, _ => Some(Ref(x)))
    Block(List(d), Ref(m).appliedToType(TypeRepr.of[String]).appliedTo(Literal(StringConstant("ok")))).asExprOf[String]
}
"#;
    let use_ = "object Use {
  def main(args: Array[String]): Unit = {
    println(Macro.params)
    println(Macro.call)
    println(Macro.poly)
  }
}
";
    let expected = "List(List(p:false:true:true:true:true))
List(List(a:false:true:true:true:true, b:false:true:true:true:true), List(c:false:true:true:true:true))
List(List())
List()
List(List(A:true:false:true:true:true, B:true:false:true:true:true), List(x:false:true:true:true:true))
List(List(p:false:true:true:true:true))
List(true, true, true, true, true, true)
List(A, B, A)
true true true
123
ok
";
    compiles_and_prints("samerunmacro-made-params", &[("Macro.scala", mac), ("Use.scala", use_)], expected);
}

/// A transparent macro that asks each question of `quotes.reflect` a definition answers.
const ASKING_MACROS: &str = r#"package lib
import scala.quoted.*
object M {
  transparent inline def ask[A](inline what: String): Any = ${ askImpl[A]('what) }
  transparent inline def ints(x: Any): Any = ${ intsImpl('x) }
  def intsImpl(x: Expr[Any])(using Quotes): Expr[Any] = x match {
    case '{ $l: List[Int] } => '{ $l.sum }
    case _ => '{ "no list" }
  }
  def askImpl[A: Type](what: Expr[String])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    val tpe = TypeRepr.of[A]
    val s = tpe.typeSymbol
    val f = s.declarations.find(_.name == "f").getOrElse(s)
    val inherited = TypeRepr.of[AnyRef].typeSymbol.methodMembers.map(_.name).toSet
    def names(l: List[Symbol]) = l.map(_.name).filterNot(inherited).sorted.mkString(",")
    Expr(what.valueOrAbort match {
      case "constructor" => tpe.memberType(s.primaryConstructor).show
      case "constructorTree" =>
        s.primaryConstructor.tree.asInstanceOf[DefDef].paramss.map(_.params.map(_.name)).toString
      case "paramSymss" => s.primaryConstructor.paramSymss.map(_.map(_.name)).toString
      case "signature" => s.primaryConstructor.signature.toString + f.signature
      case "declarations" => names(s.declarations)
      case "methods" => names(s.methodMembers)
      case "fields" => names(s.fieldMembers)
      case "types" => names(s.typeMembers)
      case "caseFields" => s.caseFields.map(c => c.name + ":" + tpe.memberType(c).widen.show).toString
      case "flags" => s"${s.flags.is(Flags.Final)} ${s.flags.is(Flags.Case)} ${f.flags.is(Flags.Lazy)}"
      case "annotations" => (s.annotations ++ f.annotations).map(_.tpe.show).filterNot(_.endsWith("SourceFile")).toString
      case "memberType" => tpe.memberType(f).widen.show
      case "tree" => f.tree.asInstanceOf[ValDef].tpt.tpe.show
      case "select" => tpe.select(f).widen.show
      case "termRef" => names(f.termRef.widen.typeSymbol.declarations)
      case "memberBases" => tpe.memberType(f).widen.baseClasses.map(_.name).toString
      case "baseClasses" => tpe.baseClasses.map(_.name).toString
      case "conforms" => (tpe <:< TypeRepr.of[Product]).toString
      case "typeRef" => s.typeMember("T").typeRef.dealias.show
      case "companion" => names(s.companionModule.moduleClass.declarations)
      case "children" => names(s.children)
      case "overridden" => f.allOverriddenSymbols.map(_.fullName).toList.toString
      case "nested" => tpe.memberType(f).widen.show
      case "structural" => (tpe <:< TypeRepr.of[{ def f: Int }]).toString
      case "classTree" => s.tree.asInstanceOf[ClassDef].body.map(_.show).toString
      case "overriding" =>
        tpe.baseClasses(1).declaredMethod("f").map(_.overridingSymbol(s).fullName).toString
    })
  }
}
"#;

/// Calls of `ASKING_MACROS`, each about a class nothing before it has typed.
const ASKING_CALLS: &str = r#"object Use {
  import lib.M.{ask, ints}
  val constructor = ask[C01]("constructor")
  val constructorTree = ask[C02[Int]]("constructorTree")
  val paramSymss = ask[C03[Int]]("paramSymss")
  val signature = ask[C04]("signature")
  val declarations = ask[C05]("declarations")
  val methods = ask[C06]("methods")
  val fields = ask[C07]("fields")
  val types = ask[C08]("types")
  val caseFields = ask[C09]("caseFields")
  val flags = ask[C10]("flags")
  val annotations = ask[C11]("annotations")
  val memberType = ask[C12]("memberType")
  val tree = ask[C13]("tree")
  val select = ask[C14]("select")
  val termRef = ask[C15]("termRef")
  val memberBases = ask[C16]("memberBases")
  val baseClasses = ask[C17]("baseClasses")
  val conforms = ask[C18]("conforms")
  val typeRef = ask[C19]("typeRef")
  val companion = ask[C20]("companion")
  val children = ask[C21]("children")
  val overridden = ask[C22]("overridden")
  val nested = ask[C23]("nested")
  val structural = ask[C24]("structural")
  val classTree = ask[C25]("classTree")
  val overriding = ask[C26]("overriding")
  def matched(l: L24) = ints(l)
  def main(args: Array[String]): Unit = {
    val asked = List(constructor, constructorTree, paramSymss, signature, declarations, methods, fields,
      types, caseFields, flags, annotations, memberType, tree, select, termRef, memberBases, baseClasses,
      conforms, typeRef, companion, children, overridden, nested, structural, classTree, overriding, matched(List(1, 2)))
    asked.foreach(println)
  }
}
"#;

/// The definitions `ASKING_CALLS` asks about.
const ASKED_DEFINITIONS: &str = r#"class C01(a: Int, b: => String)(using c: In1)
class C02[X](a: Int, b: X)
class C03[X](a: Int, b: X)
class C04(a: Int, b: In1) { def f(x: List[In1], y: V) = 1 }
class C05(a: Int, val b: String) { type T = Int; def f = 1; lazy val l = 2; object O }
class C06(a: Int) extends Base { type T = Int; override def f = 1; def g(x: String) = 2 }
class C07(a: Int, val b: String) extends Base { type T = Int; val h = 1 }
class C08(a: Int) extends Base { type T = Int; trait K; type U <: K }
case class C09(a: Int, b: List[In1])
final case class C10(a: Int) { lazy val f = 1 }
@ann class C11 { @ann def f = 1 }
class C12 { val f = List(1) }
class C13 { val f = List("") }
class C14 { def f = new In1(1) }
class C15 { def f = new In2(1) }
class C16 { val f: In3 = null }
class C17 extends In1(1) { type T = Int }
case class C18()
class C19 { type T = List[In1] }
trait C20
object C20 { def x = 1; val y = "" }
sealed trait C21
case class C21a() extends C21
object C21b extends C21
class C22 extends Base { type T = Int; override def f: Int = 1 }
class C23 { val f = lib.M.ask[C23a]("fields") }
class C23a { val f = 1; val h = List(f) }
class C24 { def f = 1 }
class C25 { val f = 1; def g(x: Int) = List(x); type T = List[Int] }
class C26 extends Mid { type T = Int; override def f = 2 }
type L24 = List[Int]
trait Mid extends Base { override def f: Any = "" }
class In1(val q: Int) extends Base { def z = 1 }
class In2(val q: Int) extends Base { def z = 1 }
class In3(val q: Int) extends Base { def z = 1 }
class V(val x: Int) extends AnyVal
trait Base { type T; def f: Any = 1; def g(x: Int): Int = x }
class ann extends scala.annotation.StaticAnnotation
"#;

/// What `ASKING_CALLS` prints.
const ASKED_ANSWERS: &str = "\
(a: scala.Int, b:  => scala.Predef.String)(c: In1)C01
List(List(X), List(a, b))
List(List(X), List(a, b))
Signature(List(scala.Int, In1),C04)Signature(List(scala.collection.immutable.List, scala.Int),scala.Int)
<init>,O,O$,T,a,b,f,l
f,g,g
a,b,h
K,T,U
List(a:scala.Int, b:scala.collection.immutable.List[In1])
true true true
List(ann, ann)
scala.collection.immutable.List[scala.Int]
scala.collection.immutable.List[java.lang.String]
In1
<init>,q,z
List(In3, Base, Object, Matchable, Any)
List(C17, In1, Base, Object, Matchable, Any)
true
scala.collection.immutable.List[In1]
<init>,x,y
C21a,C21b
List(Base.f)
java.lang.String
true
List(val f: scala.Int, def g(x: scala.Int): scala.collection.immutable.List[scala.Int], type T = scala.collection.immutable.List[scala.Int])
List(C26.f)
3
";

/// A transparent macro sees the definitions of its run that are not typed yet as dotty completes
/// them: those later in its file, before it, and in a later file (#1416).
#[test]
fn transparent_macros_complete_the_definitions_they_read() {
    let after = format!("{ASKING_CALLS}{ASKED_DEFINITIONS}");
    let before = format!("{ASKED_DEFINITIONS}{ASKING_CALLS}");
    prints_both_ways("samerunmacro-asked-after", ASKING_MACROS, &after, ASKED_ANSWERS);
    prints_both_ways("samerunmacro-asked-before", ASKING_MACROS, &before, ASKED_ANSWERS);

    let files = [("M.scala", ASKING_MACROS), ("Use.scala", ASKING_CALLS), ("Z.scala", ASKED_DEFINITIONS)];
    compiles_and_prints("samerunmacro-asked-apart", &files, ASKED_ANSWERS);
    let dir = root().join("tmp/jvm-test/samerunmacro-asked-apart-cp");
    let run = compile_against_lib(&dir, ASKING_MACROS, &files[1..]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let Some(out) = run_use(&dir) else { return };
    assert_eq!(out, ASKED_ANSWERS, "against the class path");
}

/// The cases of an enum and the order of annotations a transparent macro sees are dotty's, also for
/// definitions not typed yet, in a later file with the macro on the class path (#1416).
#[test]
fn transparent_macros_see_enum_cases_and_annotations_of_later_definitions() {
    let mac = r#"import scala.quoted.*
class a1(n: Int) extends scala.annotation.StaticAnnotation
class a2 extends scala.annotation.StaticAnnotation
object Mac:
  transparent inline def ask[A]: Any = ${ impl[A] }
  def impl[A: Type](using Quotes): Expr[Any] =
    import quotes.reflect.*
    val s = TypeRepr.of[A].typeSymbol
    val members = s :: s.declarations.filter(d => Set("d", "Ty")(d.name))
    Expr(s"${s.children.map(_.name)} ${members.map(_.annotations.map(_.tpe.typeSymbol.name))}")
"#;
    let calls = "object Use { val asked = List(Mac.ask[E], Mac.ask[O.F[Int]], Mac.ask[K]); \
                 def main(args: Array[String]): Unit = asked.foreach(println) }\n";
    let defs = "enum E { case A; case B(x: Int) }\nobject O { enum F[+T] { case N; case C(x: T) } }\n\
                @a1(1) @a2 class K { @a1(1) @a2 def d = 1; @a2 @a1(1) type Ty = Int }\n";
    let expected = "List(A, B) List(List())\nList(N, C) List(List())\n\
                    List() List(List(a2, a1), List(a2, a1), List(a1, a2))\n";
    prints_both_ways("samerunmacro-later-after", mac, &format!("{calls}{defs}"), expected);
    prints_both_ways("samerunmacro-later-before", mac, &format!("{defs}{calls}"), expected);

    let dir = root().join("tmp/jvm-test/samerunmacro-later-apart");
    let run = compile_against_lib(&dir, mac, &[("Use.scala", calls), ("Z.scala", defs)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let Some(out) = run_use(&dir) else { return };
    assert_eq!(out, expected);
}

/// `Select.unique` selects the inherited member a private one hides outside its class, and is
/// refused for a member of both sides of an intersection with different types (#1417).
#[test]
fn unique_selections_give_the_member_dotty_selects() {
    let mac = r#"import scala.quoted.*
object Mac:
  transparent inline def sel(inline x: Any, inline name: String): Any = ${ impl('x, 'name) }
  def impl(x: Expr[Any], name: Expr[String])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    Select.unique(x.asTerm.underlyingArgument, name.valueOrAbort).asExpr
"#;
    let code = r#"class A(val a: Int)
class B(a: Int, b: String) extends A(a + 1) { def own = Mac.sel(this, "a"); def text = b + a }
object Use:
  def main(args: Array[String]): Unit =
    println(Mac.sel(new B(1, ""), "a"))
    println(new B(1, "").own)
"#;
    prints_both_ways("samerunmacro-unique-private", mac, code, "2\n1\n");

    let code = "trait T1 { def n: Any }\ntrait T2 { def n: Int }\n\
                object Use { def f(x: T2 & T1) = Mac.sel(x, \"n\") }\n";
    let (_, run) = compile_against("samerunmacro-unique-met", mac, code);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("both sides of an intersection"), "{stderr}");
}

/// A transparent macro reading a definition whose inferred type needs that of the value the macro
/// initializes is a cycle, as in dotty (`Recursive value a needs type`), not an answer (#1416).
#[test]
fn transparent_macros_reading_definitions_that_need_them_do_not_compile() {
    let code = "object Use { val a = lib.M.ask[D](\"memberType\") }\nclass D { val f = Use.a }\n";
    let (_, run) = compile_against("samerunmacro-asked-cycle", ASKING_MACROS, code);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "the cycle is accepted");
    assert!(stderr.to_lowercase().contains("cyclic") || stderr.contains("Recursive"), "{stderr}");
}

/// A macro that passes the method `f` of `f()` where a value is expected is refused, as dotty's
/// E100; so is `Match.copy` of another kind of tree, by name (#1307).
#[test]
fn unapplied_methods_as_values_and_unsupported_copies_are_refused() {
    let cases = [
        ("Rec.uncalled(new S().m())", "Select"),
        ("Rec.uncalledLater(new S().m())", "Select"),
        ("Rec.matched(1 + n)", "Match.copy of another kind of tree"),
    ];
    for (i, (call, reason)) in cases.into_iter().enumerate() {
        let use_ = format!(
            "object Use {{\n  def main(args: Array[String]): Unit = {{ val n = 4; println({call}) }}\n}}\n"
        );
        let sources = [("U.scala", COPY_MACROS), ("Use.scala", use_.as_str())];
        let (_, run) = compile_sources(&format!("samerunmacro-refused-{i}"), &sources);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{call} is accepted");
        assert!(stderr.contains(reason), "{call}: {stderr}");
    }
}

/// `Select.unique` of an overloaded member fails with dotty's assertion, which the macro may
/// catch; of a member several parents declare it selects the one dotty's `member` keeps (#1417).
#[test]
fn unique_selections_of_overloaded_members_fail_the_assertion() {
    let mac = "import scala.quoted.*
object Mac:
  inline def sel(inline x: Any, inline name: String): String = ${ impl('x, 'name) }
  def impl(x: Expr[Any], name: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = x.asTerm.underlyingArgument
    try Expr(Select.unique(q, name.valueOrAbort).symbol.owner.name)
    catch case e: AssertionError => Expr(e.getMessage)
";
    let code = "class C { def f: Int = 1; def f(x: Int): Int = x }
trait A { def g: Int; def h(x: Int): Int = x }
trait B { def g: Int; def h(x: String): Int = 1 }
class D extends A, B { def g: Int = 1 }
object Use:
  val ab: A & B = new D
  def main(args: Array[String]): Unit =
    println(Mac.sel(new C, \"f\"))
    println(Mac.sel(new D, \"g\"))
    println(Mac.sel(ab, \"g\"))
    println(Mac.sel(ab, \"h\"))
";
    let overloaded = |name: &str| {
        format!(
            "assertion failed: The symbol `{name}` is overloaded. The method Select.unique can only be \
             used for non-overloaded symbols.\n"
        )
    };
    let expected = format!("{}D\nB\n{}", overloaded("f"), overloaded("h"));
    compiles_and_prints("samerunmacro-unique", &[("Mac.scala", mac), ("Use.scala", code)], &expected);
}

/// Type checks of type lambdas and types with them as arguments are decided as dotty decides
/// them (#1419).
#[test]
fn type_checks_of_type_lambdas_are_decided() {
    let mac = "import scala.quoted.*
object Mac:
  inline def sub[A <: AnyKind, B <: AnyKind]: String = ${ impl[A, B] }
  def impl[A <: AnyKind: Type, B <: AnyKind: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val (a, b) = (TypeRepr.of[A], TypeRepr.of[B])
    Expr(s\"${a <:< b} ${b <:< a} ${a =:= b}\")
";
    let code = "trait Cache[F[_], K]
trait Co[+F[_]]
trait P2[F[_, _]]
trait HK[F[_[_]]]
class Inv[A]
object Use:
  def main(args: Array[String]): Unit =
    println(Mac.sub[Cache[({ type Out[In] = Option[Double] })#Out, Int], Cache[Option, Int]])
    println(Mac.sub[Cache[[X] =>> Option[X], Int], Cache[Option, Int]])
    println(Mac.sub[Co[[X] =>> Some[X]], Co[Option]])
    println(Mac.sub[P2[[A, B] =>> Either[A, B]], P2[[A, B] =>> Either[B, A]]])
    println(Mac.sub[HK[[F[_]] =>> F[Int]], HK[[F[_]] =>> F[String]]])
    println(Mac.sub[[X <: String] =>> Option[X], [X] =>> Option[X]])
    println(Mac.sub[[X] =>> X & Int, [X] =>> X])
    println(Mac.sub[[X] => X => X, [Y] => Y => Any])
";
    let expected = "false false false\ntrue true true\ntrue false false\nfalse false false\n\
                    false false false\nfalse true false\ntrue false false\ntrue false false\n";
    compiles_and_prints("samerunmacro-lambdas", &[("Mac.scala", mac), ("Use.scala", code)], expected);
}

const PROJECTED_MACROS: &str = r#"import scala.quoted.*
object Mac:
  inline def code(inline x: Any): String = ${ impl('x) }
  inline def plain(x: Any): String = ${ impl('x) }
  def impl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.asTerm.show.replaceAll("\\s+", " "))
  inline def member(inline c: C): String = code(c.a + 1)
  inline def quoted(inline c: C): String = ${ impl('{ c.a + 1 }) }
  inline def twice(inline x: Int): String = code(x * 2)
class C(val a: Int, val b: Int)
class I(val a: Int) { println("init") }
case class P[A](a: A)
"#;

/// Calls whose arguments select parameters of new instances: reduced where the selection is the
/// whole inline argument or in the inline method's own code, kept inside a larger argument and for
/// a class with initialization code, the effects of the other arguments kept in order (dotty's
/// `normalizeBinding` and `InlineTyper.typedSelect`).
const PROJECTED_CALLS: &str = r#"object Use:
  def f(): Int = { println("f"); 7 }
  def g(): Int = { println("g"); 8 }
  def main(args: Array[String]): Unit =
    println(Mac.code(new C(1, 2).a))
    println(Mac.code(P(1).a))
    println(Mac.code(new C(1, 2).a + 1))
    println(Mac.code(P(new C(1, 2)).a.a))
    println(Mac.code(new I(1).a))
    println(Mac.code(new C(f(), 2).a))
    println(Mac.code(new C(1, f()).a))
    println(Mac.code(new C(f(), g()).a))
    println(Mac.code(new C(f(), g()).b))
    println(Mac.code { f(); new C(1, 2).a })
    println(Mac.code { val z = 1; new C(z, 2).a })
    println(Mac.member(new C(1, 2)))
    println(Mac.member(new C(new C(3, 4).a, 2)))
    println(Mac.member(new C(f(), g())))
    println(Mac.quoted(new C(1, 2)))
    println(Mac.quoted(new C(new C(3, 4).a + 1, 2)))
    println(Mac.twice(new C(3, 4).a))
    println(Mac.twice(new C(3, 4).a + 1))
"#;

const PROJECTED: &str = "\
1
1
new C(1, 2).a.+(1)
P.apply[C](new C(1, 2)).a.a
new I(1).a
Use.f()
{ Use.f() 1 }
{ val ev$1: scala.Int = Use.f() Use.g() ev$1 }
{ Use.f() Use.g() }
{ Use.f() new C(1, 2).a }
{ val z: scala.Int = 1 z }
2
4
{ val ev$2: scala.Int = Use.f() Use.g() (ev$2: scala.Int) }.+(1)
2
5
6
new C(3, 4).a.+(1).*(2)
";

/// Macros see the arguments their inline method reduced as dotty's do (#1418).
#[test]
fn selections_from_new_instances_in_macro_arguments_are_reduced() {
    let sources = [("Mac.scala", PROJECTED_MACROS), ("Use.scala", PROJECTED_CALLS)];
    compiles_and_prints("samerunmacro-projected", &sources, PROJECTED);
}

/// Selections from a new instance that take no argument of the call: the instance made by a
/// secondary constructor or with several clauses, whose field another argument initializes, and
/// repeated parameters.
#[test]
fn selections_from_new_instances_give_the_values_of_the_fields() {
    let code = r#"class Sec(val a: Int, val b: Int) { def this(x: Int) = this(x * 10, 9) }
class Name(val a: Int) { def this(s: String) = this(s.length) }
case class Two(a: Int)(val b: Int)
class Vs(val n: Int, val xs: Int*)
case class Cvs(n: Int, xs: Int*)
object I:
  inline def id(inline x: Any): Any = x
  inline def a(inline s: Sec): Int = s.a
  def t(x: Int) = { println("t" + x); x }
object Use:
  def main(args: Array[String]): Unit =
    println(List(I.id(new Sec(1).a), I.a(new Sec(1)), I.id(new Sec(1, 2).a), I.id(new Name("abc").a)))
    println(List(I.id(Two(1)(2).a), I.id(Two(1)(2).b)))
    println(I.id(new Vs(1, I.t(2), 3).xs))
    println(I.id(new Vs(1, I.t(2)).n))
    println(I.id(Cvs(1, I.t(2)).n))
    println(I.id(Cvs(I.t(1), 2).xs))
    println(I.id(Cvs(1, Seq(4, 5)*).xs))
"#;
    let expected =
        "List(10, 10, 1, 3)\nList(1, 2)\nt2\nArraySeq(2, 3)\nt2\n1\nt2\n1\nt1\nArraySeq(2)\nList(4, 5)\n";
    compiles_and_prints("samerunmacro-fields", &[("Use.scala", code)], expected);
}

const CHECKED_POSITION_MACROS: &str = r#"import scala.quoted.*
object Mac:
  inline def arg(inline x: Any): Int = ${ argImpl('x) }
  inline def id(inline x: Int): Int = x
  inline def args(inline xs: Any*): Int = ${ argsImpl('xs) }
  inline def own(inline x: Int): Int = ${ argImpl('{ x + 1 }) }
  def shown(using q: Quotes)(x: Expr[Any]): Unit =
    import q.reflect.*
    val p = x.asTerm.pos
    report.error(s"${p.sourceCode} ${p.start} ${p.end} ${p.startLine} ${p.startColumn} ${p.sourceFile.path}", p)
  def argImpl(x: Expr[Any])(using Quotes): Expr[Int] = { shown(x); '{ 0 } }
  def argsImpl(xs: Expr[Seq[Any]])(using Quotes): Expr[Int] =
    xs match { case Varargs(es) => es.foreach(shown); case _ => }
    '{ 0 }
"#;

const CHECKED_POSITIONS: &str = r#"import scala.compiletime.testing.*
object Use:
  def p(es: List[Error]): Unit = println(es.map(e => (e.message, e.lineContent, e.column)))
  def main(args: Array[String]): Unit =
    p(typeCheckErrors("Mac.arg(1 + 2)"))
    p(typeCheckErrors("val z = 1;\n  Mac.arg(z + 2)"))
    p(typeCheckErrors("Mac.arg(Mac.id(3))"))
    p(typeCheckErrors("Mac.args(1 + 2, \"é\", 3)"))
    println(typeChecks("Mac.arg(1 + 2)"))
"#;

/// A macro reports at its arguments in code of `typeCheckErrors`, with their positions in that code
/// (#1381); a tree of the inline method's own quote there is refused.
#[test]
fn macro_arguments_in_checked_code_have_its_positions() {
    let expected = r#"List((Some(1 + 2) 8 13 0 8 tasty-reflect,Mac.arg(1 + 2),8))
List((Some(z + 2) 21 26 1 10 tasty-reflect,  Mac.arg(z + 2),10))
List((Some(Mac.id(3)) 8 17 0 8 tasty-reflect,Mac.arg(Mac.id(3)),14))
List((Some(3) 21 22 0 21 tasty-reflect,Mac.args(1 + 2, "é", 3),21), (Some("é") 16 19 0 16 tasty-reflect,Mac.args(1 + 2, "é", 3),16), (Some(1 + 2) 9 14 0 9 tasty-reflect,Mac.args(1 + 2, "é", 3),9))
false
"#;
    prints_both_ways("samerunmacro-checked-args", CHECKED_POSITION_MACROS, CHECKED_POSITIONS, expected);

    let code = "object Use { def f = scala.compiletime.testing.typeCheckErrors(\"Mac.own(1)\") }\n";
    let (_, run) = compile_against("macro-checked-own", CHECKED_POSITION_MACROS, code);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("a position outside the sources"), "{stderr}");
}

/// Code of `typeChecks` calling an inline method that calls a macro of the run suspends the file
/// with the `typeChecks` call, not that of the inline method, whose objects the code then lacked.
#[test]
fn inline_methods_calling_macros_of_the_run_in_checked_code_suspend_the_caller() {
    let mac = r#"import scala.quoted.*
import scala.compiletime.testing.*
object Mac:
  inline def mac(inline x: Int): Int = ${ impl('x) }
  inline def via(inline x: Int): Int = mac(x)
  inline def ok(inline s: String): Boolean = typeChecks(s)
  def impl(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + 1 }
"#;
    let code = r#"import scala.compiletime.testing.*
object Use:
  def main(args: Array[String]): Unit =
    println(typeChecks("Mac.via(1)"))
    println(typeCheckErrors("Mac.via(1)"))
    println(Mac.ok("Mac.via(1)"))
    println(typeChecks("Mac.via(true)"))
"#;
    prints_both_ways("samerunmacro-checked-via", mac, code, "true\nList()\ntrue\nfalse\n");
}

/// The members a macro looks up from the symbol of an alias of a refinement, of a type lambda and
/// of a bounded higher-kinded type are those of the class behind it, as dotty's `lookupPrefix`
/// gives them (#1421).
#[test]
fn members_are_looked_up_through_refined_and_higher_kinded_aliases() {
    let mac = r#"import scala.quoted.*
trait D[A] { type R; type E <: AnyRef; def f(a: A): R; val v: Int = 1 }
object D:
  type Aux[R0, E0, A] = D[A] { type R = R0; type E = E0 }
  type Plain = D[Int] { type R = Int }
  type More[A] = D[A] { type X = A }
  type Nest[A] = Aux[A, String, A]
  type Upper[X] <: D[X]
  type Curried = [X] =>> [Y] =>> D[Either[X, Y]]
object Mac:
  inline def ask: String = ${ impl }
  def impl(using Quotes): Expr[String] =
    import quotes.reflect.*
    def show(s: Symbol) = if s.isNoSymbol then "-" else s.fullName
    val lines = List("Aux", "Plain", "More", "Nest", "Upper", "Curried").map { n =>
      val s = TypeRepr.of[D.type].typeSymbol.typeMember(n)
      s"$n ${List("R", "E", "X").map(n => show(s.typeMember(n)))} ${s.methodMember("f").map(show)} ${show(s.fieldMember("v"))}"
    }
    Expr(lines.mkString("\n"))
"#;
    let code = "object Use { def main(args: Array[String]): Unit = println(Mac.ask) }\n";
    let members = "List(D.R, D.E, -) List(D.f) D.v\n";
    let expected = ["Aux", "Plain", "More", "Nest", "Upper", "Curried"].map(|n| format!("{n} {members}"));
    prints_both_ways("samerunmacro-alias-members", mac, code, &expected.concat());
}

/// An implicit argument a macro finds in code of `typeCheckErrors` has the position of the call in
/// that code, or of the outer call in the file (#1381), and a listed message has no colors, as dotty's `Diagnostic.message`.
#[test]
fn implicits_found_in_checked_code_have_its_position() {
    let mac = r#"import scala.quoted.*
trait D[A]
object D { implicit val int: D[Int] = new D[Int] {} }
object Mac:
  inline def errors(inline code: String): List[scala.compiletime.testing.Error] =
    scala.compiletime.testing.typeCheckErrors(code)
  transparent inline def find[A]: Int = ${ findImpl[A] }
  transparent inline def colored[A]: Int = ${ coloredImpl[A] }
  def findImpl[A: Type](using Quotes): Expr[Int] =
    import quotes.reflect.*
    val p = Expr.summon[D[A]].get.asTerm.pos
    report.errorAndAbort(s"${p.sourceCode} ${p.start} ${p.end} ${p.startLine} ${p.sourceFile.name}", p)
  def coloredImpl[A: Type](using Quotes): Expr[Int] =
    import quotes.reflect.*
    report.errorAndAbort(TypeRepr.of[List[A]].show(using Printer.TypeReprAnsiCode) + " \u001b[1;31mred\u001b[0m \u001b[x")
"#;
    let code = r#"import scala.compiletime.testing.*
object Use:
  def p(es: List[Error]): Unit = println(es.map(e => (e.message, e.lineContent, e.column)))
  def main(args: Array[String]): Unit =
    p(typeCheckErrors("Mac.find[Int]"))
    p(typeCheckErrors("val a = 1;\n  Mac.find[Int]"))
    p(typeCheckErrors("Mac.colored[Int]"))
    p(Mac.errors("val a = 1; Mac.find[Int]"))
"#;
    let checked = "List((Some() 0 0 0 tasty-reflect,Mac.find[Int],0))
List((Some() 13 13 1 tasty-reflect,  Mac.find[Int],2))
List((scala.collection.immutable.List[scala.Int] red \u{1b}[x,Mac.colored[Int],11))\n";
    let through = "List((Some() 322 322 7 Use.scala,    p(Mac.errors(\"val a = 1; Mac.find[Int]\")),6))\n";
    let expected = &format!("{checked}{through}");
    prints_both_ways("samerunmacro-checked-found", mac, code, expected);
}

/// `Flags.show` of the constructors of Java classes (`assertTrue(new String(bytes) == "a")` of ZIO).
#[test]
fn flags_of_java_constructors_are_shown() {
    let mac = r#"import scala.quoted.*
object Mac:
  inline def flags(inline x: Any): String = ${ impl('x) }
  def impl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    x.asTerm.underlyingArgument match
      case Apply(f, _) => Expr(s"${f.symbol.owner.fullName} ${f.symbol.flags.show}")
"#;
    let code = r#"object Use:
  def main(args: Array[String]): Unit =
    println(Mac.flags(new String(new Array[Byte](0))))
    println(Mac.flags(new java.util.Date()))
    println(Mac.flags(new ProcessBuilder("a", "b")))
    println(Mac.flags(new java.util.ArrayList[Int](3)))
    println(Mac.flags(new java.util.AbstractMap.SimpleEntry[Int, Int](1, 2)))
"#;
    let expected = "java.lang.String Flags.JavaDefined | Flags.Method\njava.util.Date Flags.JavaDefined | Flags.Method\njava.lang.ProcessBuilder Flags.JavaDefined | Flags.Method\njava.util.ArrayList Flags.JavaDefined | Flags.Method\njava.util.AbstractMap$.SimpleEntry Flags.JavaDefined | Flags.Method\n";
    prints_both_ways("samerunmacro-java-constructors", mac, code, expected);
}

/// `Term.underlying` and `underlyingArgument` keep the references to the definitions in a macro's
/// argument, to those the macro makes and to those of a quote read again, so that their right-hand
/// sides run once (#1441); others are replaced by what dotty's symbols keep, in the last quote
/// without its bug (`docs/upstream-bugs.md`, 207).
#[test]
fn underlying_terms_evaluate_the_arguments_of_inlined_calls_once() {
    let mac = r#"import scala.quoted.*
object I:
  inline def two(x: Int, y: Int): Int = y + x + x
  inline def by(x: => Int): Int = x + x
  inline def nested(x: Int): Int = two(x, x) + x
object Mac:
  inline def body(inline v: Int): Int = ${ bodyImpl('v) }
  inline def bodyVal(v: Int): Int = ${ bodyImpl('v) }
  def bodyImpl(v: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    v.asTerm.underlying match
      case Inlined(_, bs, e) => Block(bs, '{ ${ e.asExprOf[Int] } * ${ e.asExprOf[Int] } }.asTerm).asExprOf[Int]
      case t => t.asExprOf[Int]
  inline def argument(inline v: Int): Int = ${ argumentImpl('v) }
  def argumentImpl(v: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    v.asTerm.underlyingArgument.asExprOf[Int]
  inline def let(inline v: Int): Int = ${ letImpl('v) }
  def letImpl(v: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val t = ValDef.let(Symbol.spliceOwner, v.asTerm)(r => '{ ${ r.asExprOf[Int] } + ${ r.asExprOf[Int] } }.asTerm)
    t.underlying.asExprOf[Int]
  inline def show(inline v: Any): String = ${ showImpl('v) }
  inline def showVal(v: Any): String = ${ showImpl('v) }
  inline def inBody(inline v: Int): String = { val z = v; show(z + z) }
  def showImpl(v: Expr[Any])(using Quotes): Expr[String] = Expr(shown(v))
  def shown(v: Expr[Any])(using Quotes): String =
    import quotes.reflect.*
    val (u, a) = (v.asTerm.underlying.show, v.asTerm.underlyingArgument.show)
    s"$u | $a".replaceAll("proxy[0-9]+", "p").replaceAll("\\s+", " ")
  inline def inQuotes(inline v: Int): String = ${ quotesImpl('v) }
  def quotesImpl(v: Expr[Int])(using Quotes): Expr[String] =
    def quote = '{ val q = 5; q + q }
    val outside = '{ val o = 6; o }
    Expr(List(quote, quote, '{ val r = $outside; 1 }, '{ val r = $v; r }).map(shown).mkString("\n"))
"#;
    let code = r#"object Use:
  val sb = new StringBuilder
  def t(i: Int): Int = { sb.append(i).append(' '); i }
  def p(i: Int): Unit = { println(s"$i: ${sb.toString.trim}"); sb.clear() }
  def main(args: Array[String]): Unit =
    p(Mac.body(I.two(t(1), t(2))))
    p(Mac.body(I.nested(t(1))))
    p(Mac.body(I.by(t(1))))
    p(Mac.body { val a = t(3); a + a })
    p(Mac.bodyVal(I.two(t(1), t(2))))
    p(Mac.argument(I.two(t(1), t(2))))
    p(Mac.let(t(1)))
    val local = t(4)
    val inlined = I.two(t(5), t(6))
    sb.clear()
    p(Mac.body(local))
    p(Mac.body(inlined))
    println(Mac.show(I.two(t(1), local)))
    println(Mac.show(inlined))
    println(Mac.showVal { val a = t(1); a + local })
    println(Mac.inBody(I.by(t(1))))
    println(Mac.inQuotes(t(1)))
"#;
    let by = "{ def x$p: scala.Int = Use.t(1) (x$p.+(x$p): scala.Int) }";
    let expected = format!(
        "16: 1 2
16: 1
4: 1 1 1 1
6: 3
16: 1 2 1 2 2 1 1 2 1 1
4: 1 2
2: 1
4: 4
16: 5 6
{{ val x$p: scala.Int = Use.t(1) (Use.t(4).+(x$p).+(x$p): scala.Int) }} | \
{{ val x$p: scala.Int = Use.t(1) (local.+(x$p).+(x$p): scala.Int) }}
I.two(Use.t(5), Use.t(6)) | inlined
{{ val a: scala.Int = Use.t(1) Use.t(1).+(Use.t(4)) }} | {{ val a: scala.Int = Use.t(1) a.+(local) }}
{by}.+({by}) | z.+(z)
{{ val q: scala.Int = 5 5.+(5) }} | {{ val q: scala.Int = 5 q.+(q) }}
{{ val q: scala.Int = 5 q.+(q) }} | {{ val q: scala.Int = 5 q.+(q) }}
{{ val r: scala.Int = {{ val o: scala.Int = 6 (o: scala.Int) }} 1 }} | \
{{ val r: scala.Int = {{ val o: scala.Int = 6 (o: scala.Int) }} 1 }}
{{ val r: scala.Int = Use.t(1) (Use.t(1): scala.Int) }} | {{ val r: scala.Int = Use.t(1) (r: scala.Int) }}
"
    );
    prints_both_ways("samerunmacro-underlying", mac, code, &expected);
}
