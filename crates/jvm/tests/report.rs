//! The report scivolo-jvm writes with `--report` for build tools: classes, main classes and
//! problems.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs scivolo-jvm with `--no-javac --report` and `args` on `files` (name, text), written into
/// tmp/jvm-test/report-`name`; returns the run, the report's records split into fields, the output
/// directory and the source directory.
fn report(name: &str, args: &[&str], files: &[(&str, &str)]) -> (Output, Vec<Vec<String>>, PathBuf, PathBuf) {
    let dir = root().join("tmp/jvm-test").join(format!("report-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let (src, out, report) = (dir.join("src"), dir.join("out"), dir.join("report.tsv"));
    std::fs::create_dir_all(&src).expect("a source directory");
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(file, text)| {
            std::fs::write(src.join(file), text).expect("a source");
            src.join(file)
        })
        .collect();
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--no-javac", "--report"])
        .arg(&report)
        .arg("-d")
        .arg(&out)
        .args(args)
        .args(&paths)
        .output()
        .expect("running scivolo-jvm");
    let text = std::fs::read_to_string(&report).expect("a report");
    let records = text.lines().map(|l| l.split('\t').map(str::to_owned).collect()).collect();
    (run, records, out, src)
}

fn path(src: &Path, file: &str) -> String {
    src.join(file).to_string_lossy().into_owned()
}

#[test]
fn reports_classes_and_main_classes_and_leaves_java_to_the_caller() {
    let main = "object Main:\n  def main(args: Array[String]): Unit = println(Util.name)\n";
    let util = "public class Util { public static String name = \"util\"; }\n";
    let (run, records, out, src) = report("accepted", &[], &[("Main.scala", main), ("Util.java", util)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let scala = path(&src, "Main.scala");
    for class in ["Main.class", "Main$.class"] {
        assert!(records.contains(&vec!["class".into(), class.into(), scala.clone()]), "{records:?}");
    }
    assert!(!records.iter().any(|r| r[0] == "api"), "{records:?}");
    assert!(records.contains(&vec!["main".into(), "Main".into(), scala.clone()]), "{records:?}");
    assert_eq!(records.iter().filter(|r| r[0] == "main").count(), 1, "{records:?}");
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
    assert!(out.join("Main.class").exists() && !out.join("Util.class").exists());
}

#[test]
fn reports_the_api_test_discovery_reads() {
    let specs = "package specs\n\
                 trait Suite\n\
                 abstract class Base extends Suite\n\
                 class MySpec extends Base\n\
                 object Runner:\n  def main(args: Array[String]): Unit = ()\n\
                 object Outer:\n  class Nested\n\
                 class Annotated:\n  @deprecated def old(): Unit = ()\n\
                 class Built @deprecated() ()\n\
                 trait Launch:\n  def main(args: Array[String]): Unit = ()\n\
                 object Started extends Launch\n\
                 def local(): Unit =\n  class Local\n  ()\n";
    let (run, records, _, src) = report("api", &["--zinc-api"], &[("Specs.scala", specs)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let file = path(&src, "Specs.scala");
    let has =
        |fields: &[&str]| records.iter().any(|r| r.iter().map(String::as_str).eq(fields.iter().copied()));
    assert!(has(&["class", "specs/MySpec.class", &file, "specs.MySpec", "specs.MySpec"]), "{records:?}");
    let bases = r"specs.Base\nspecs.Suite\njava.lang.Object\nscala.Matchable\nscala.Any";
    let api = ["api", &file, "specs.MySpec", "class", "true", "true", "false", bases, ""];
    let my_spec =
        records.iter().find(|r| r.len() == 12 && r[..9] == api).unwrap_or_else(|| panic!("{records:?}"));
    assert!(my_spec[9].len() == 16 && my_spec[10] == "0000000000000000" && my_spec[11] == "false");
    assert!(has(&["class", "specs/Outer$Nested.class", &file, "specs.Outer$Nested", "specs.Outer$.Nested"]));
    let after = |name: &str| {
        let at =
            records.iter().position(|r| r[0] == "api" && r[2] == name).unwrap_or_else(|| panic!("{name}"));
        records[at + 1].clone()
    };
    assert_eq!(after("specs.Runner"), ["def", "main", "true", "true", ""], "{records:?}");
    assert_eq!(after("specs.Started"), ["def", "main", "true", "true", ""], "{records:?}");
    assert_eq!(after("specs.Annotated"), ["def", "old", "true", "false", "scala.deprecated"], "{records:?}");
    assert_eq!(after("specs.Built"), ["def", "<init>", "true", "false", "scala.deprecated"], "{records:?}");
    assert!(has(&["class", "specs/Specs$package$Local$1.class", &file]), "{records:?}");
}

#[test]
fn reports_type_errors_with_their_positions() {
    let bad = "object Bad:\n  val n: Int = \"one\"\n";
    let good = "object Good:\n  val m: Int = 1\n";
    let (run, records, out, src) = report("errors", &[], &[("Bad.scala", bad), ("Good.scala", good)]);
    assert!(!run.status.success());
    let errors: Vec<&Vec<String>> = records.iter().filter(|r| r[0] == "problem").collect();
    let [error] = errors[..] else { panic!("{records:?}") };
    let expected =
        ["problem", "error", &path(&src, "Bad.scala"), "2", "15", "27", "  val n: Int = \"one\"", "E007"];
    assert_eq!(error[..8], expected, "{records:?}");
    assert!(error[8].starts_with("Found:    (\"one\" : String)\\nRequired: Int"), "{records:?}");
    assert!(!records.iter().any(|r| r[0] == "class") && !out.exists(), "{records:?}");
}

#[test]
fn reports_the_warnings_of_files_with_errors() {
    let bad = "object Bad:\n  def f(): Int =\n    1\n    2\n  val n: Int = \"one\"\n";
    let good = "object Good:\n  val m: Int = 1\n";
    let alone: &[(&str, &str)] = &[("Bad.scala", bad)];
    let beside: &[(&str, &str)] = &[("Bad.scala", bad), ("Good.scala", good)];
    for (name, files) in [("warned-alone", alone), ("warned-beside", beside)] {
        let (run, records, _, _) = report(name, &[], files);
        assert!(!run.status.success());
        let problems: Vec<(&str, &str)> =
            records.iter().filter(|r| r[0] == "problem").map(|r| (r[1].as_str(), r[3].as_str())).collect();
        assert_eq!(problems, [("warning", "3"), ("error", "5")], "{name}: {records:?}");
    }
}

/// Lambdas of several parameters over named tuples call the collection's methods, not the
/// deprecated `IterableOnceExtensionMethods` (#1499).
#[test]
fn reports_no_deprecation_for_lambdas_over_named_tuples() {
    let source = root().join("tests/jvm/namedtuplelambdas/namedtuplelambdas.scala");
    let text = std::fs::read_to_string(source).expect("the program");
    let (run, records, _, _) =
        report("named-tuple-lambdas", &["--scalac-option=-deprecation"], &[("N.scala", &text)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
}

#[test]
fn reports_the_warnings_of_the_parser() {
    let warned = "trait A\ntrait B\nclass C {\n  private[this] val a: Int = 1\n  \
                  def f(x: A with B): Int = a\n}\n";
    let (run, records, _, _) = report("parser-warnings", &[], &[("P.scala", warned)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = records
        .iter()
        .filter(|r| r[0] == "problem")
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    assert_eq!(problems, [["warning", "4", "9", ""], ["warning", "5", "13", "E003"]], "{records:?}");
}

#[test]
fn reports_a_dollar_in_a_val_pattern_once() {
    let source = "package sdbcatch\n\nobject Catch:\n  def f(h: Throwable => Int): Int = try 1 catch h\n  \
                  val a$ = 2\n";
    let (run, records, _, _) = report("dollar-once", &[], &[("Catch.scala", source)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    assert_eq!(problems, [["warning", "5", "6", "E230"]], "{records:?}");
    assert_eq!(String::from_utf8_lossy(&run.stderr).matches("should not contain").count(), 1);
}

#[test]
fn reports_uses_of_deprecated_jdk_members() {
    let source = "object H:\n  def d = new java.util.Date(2020, 1, 1)\n  def n = new java.util.Date()\n  \
                  def i = Thread.currentThread.getId\n";
    let (run, records, _, _) =
        report("jdk-deprecated", &["--scalac-option", "-deprecation"], &[("H.scala", source)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[8].as_str()])
        .collect();
    let date =
        "constructor Date in class Date is deprecated: see corresponding Javadoc for more information.";
    let id = "method getId in class Thread is deprecated: see corresponding Javadoc for more information.";
    assert_eq!(problems, [["warning", "2", "14", date], ["warning", "4", "31", id]], "{records:?}");
}

#[test]
fn reports_no_looping_or_deprecation_warnings_beside_errors_of_illegal_paths() {
    let source = "//> using options -source future -deprecation\nobject N:\n  \
                  trait Sub { type M; type L <: M; type U >: M; type M2 >: L <: U }\n  class Box[V](val v: V)\n  \
                  class Caster[LL, UU]:\n    trait S2 { type L = LL; type U = UU }\n    \
                  final lazy val nothing: Nothing = nothing\n    final lazy val sub: S2 & Sub = nothing\n    \
                  final lazy val box: Box[S2 & Sub] = new Box(nothing)\n    def upcast(t: box.v.M2): box.v.M2 = t\n    \
                  @deprecated(\"d\", \"1\") def d = 1\n    def e = d\n";
    let (run, records, _, _) = report("legal-paths", &[], &[("N.scala", source)]);
    assert!(!run.status.success());
    let warnings = records.iter().filter(|r| r[0] == "problem" && r[1] == "warning").count();
    let errors = (records.iter().filter(|r| r[0] == "problem" && r[1] == "error"))
        .filter(|r| r[8].contains("is not a legal path"))
        .count();
    assert_eq!((warnings, errors > 0), (0, true), "{records:?}");
}

#[test]
fn reports_unchecked_type_tests_unless_unchecked() {
    let tests = "object W:\n  def quiet[T](x: Any): Option[T] = x match\n    case v: T @unchecked => Some(v)\n    \
                 case _ => None\n  def warned[T](x: Any): Option[T] = x match\n    case v: T => Some(v)\n    \
                 case _ => None\n  def either[T, U](x: Any): Int = x match\n    case _: ((T @unchecked) | U) => 1\n    \
                 case _ => 0\n  def both[T, U](x: Any): Int = x match\n    case _: ((T @unchecked) & U) => 1\n    \
                 case _ => 0\n";
    let (run, records, _, _) = report("unchecked", &[], &[("W.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 3]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str()])
        .collect();
    assert_eq!(problems, [["warning", "6", "9"], ["warning", "12", "9"]], "{records:?}");
}

/// Type tests whose type arguments the value's type does not determine warn as dotty's do; those
/// it determines, also an invariant one bounded by a final class, pattern-bound arguments and the
/// cases of an `@unchecked` selector do not.
#[test]
fn reports_unchecked_type_arguments() {
    let tests = "object U:\n  def c[T, V](x: Any) = x match\n    case v: (T @unchecked, V) => 1\n    \
                 case _ => 0\n  def g[T](x: Any) = x match\n    case v: List[T] => 1\n    case _ => 0\n  \
                 def h[T](x: Option[T]) = x match\n    case v: Some[T] => 1\n    case _ => 0\n  \
                 def k(x: Any) = x match\n    case v: List[t] => 1\n    case v: Option[?] => 2\n    \
                 case _ => 0\n  def u[K](xs: IterableOnce[K]) = (xs: @unchecked) match\n    \
                 case hs: scala.collection.mutable.HashSet[K] => 1\n    case _ => 0\n  \
                 def b(x: scala.collection.mutable.ListBuffer[? <: String]) = x match\n    \
                 case v: scala.collection.mutable.ListBuffer[String] => 1\n    case _ => 0\n";
    let (run, records, _, _) = report("uncheckedargs", &[], &[("U.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    let null_only = ["warning", "20", "9", "E121"];
    let e092 = [["warning", "3", "9", "E092"], ["warning", "6", "9", "E092"]];
    assert_eq!(problems, [null_only, e092[0], e092[1]], "{records:?}");
    let because = "its type arguments can't be determined from Any";
    let unchecked = records.iter().filter(|r| r[0] == "problem" && r[7] == "E092");
    assert!(unchecked.into_iter().all(|r| r.iter().any(|f| f.contains(because))));
}

/// A typed case that earlier cases without guards cover, or that matches no value of the
/// selector's type once a later case is reachable, warns as unreachable at its pattern, which
/// hides its unchecked warning; a numeric value or a box may match a union's operand.
#[test]
fn reports_typed_cases_earlier_cases_cover() {
    let tests = "class Cell[+T](val t: T)\nclass A\nclass B\nobject C:\n  \
                 def f(x: AnyRef) = x match { case c: Cell[Any] => 2; case c: Cell[Int] => 3; case _ => 0 }\n  \
                 def g[T, U](x: Any) = x match\n    case _: ((T @unchecked) | U) => 1\n    \
                 case _: ((T @unchecked) & U) => 2\n    case _ => 0\n  \
                 def h(x: AnyRef) = x match { case _: String if x == null => 1; case _: String => 2; case _ => 0 }\n  \
                 def j(x: A) = x match\n    case _: (B | String) => 1\n    case _ => 0\n  \
                 def k(x: Int | String) = x match { case _: Long => 1; case _ => 0 }\n  \
                 def l(x: Integer | String) = x match { case _: Int => 1; case _ => 0 }\n  \
                 def m(x: 1 | String) = x match { case _: Long => 1; case _ => 0 }\n";
    let (run, records, _, _) = report("covered", &[], &[("C.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    let unreachable = |line, column| ["warning", line, column, "E030"];
    assert_eq!(
        problems,
        [unreachable("5", "60"), unreachable("8", "9"), unreachable("12", "9")],
        "{records:?}"
    );
}

/// A wildcard or variable case that earlier cases without guards cover but for `null` warns
/// once as reachable only by `null` (E121), as unreachable (E030) where `null` is covered too or
/// is no value of the selector's type, an object's or a value class's; an `IArray` pattern keeps
/// its type argument as an `Array` pattern does.
#[test]
fn reports_wildcard_cases_earlier_cases_cover_but_for_null() {
    let tests = "object C:\n  \
                 def k(x: String) = x match { case _: String => 1; case _: String => 3; case _ => 0 }\n  \
                 def a(x: String) = x match { case _: String => 1; case y => 0 }\n  \
                 def b(x: String) = x match { case _: String => 1; case null => 2; case _ => 0 }\n  \
                 def c(x: Int) = x match { case _: Int => 1; case _ => 0 }\n  \
                 def d(x: String) = x match { case _: String => 1; case _ if x.isEmpty => 2; case _ => 0 }\n  \
                 def e(x: String) = x match { case _ => 1; case _ => 0 }\n  \
                 def f(x: None.type) = x match { case _: None.type => 1; case _ => 0 }\n  \
                 def g(x: AnyRef) = x match { case _: String => 1; case _ => 0 }\n  \
                 def h(x: String | Int) = x match { case _: String => 1; case _: Int => 2; case _ => 0 }\n  \
                 def i(x: Any) = x match { case _: Any => 1; case _ => 0 }\n  \
                 def j(x: String) = x match { case s: String if s.isEmpty => 1; case _ => 0 }\n  \
                 def m[T](xs: IArray[T]) = xs match { case ys: IArray[Object] @unchecked => 1; case _ => 0 }\n  \
                 def o[T](xs: T) = xs match { case ys: T @unchecked => 1; case _ => 0 }\n";
    let (run, records, _, _) = report("null-only", &[], &[("C.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 3]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    let expected = [
        ["2", "57", "E030"],
        ["2", "78", "E121"],
        ["3", "57", "E121"],
        ["4", "73", "E030"],
        ["5", "51", "E030"],
        ["6", "57", "E121"],
        ["7", "49", "E030"],
        ["8", "63", "E030"],
        ["10", "81", "E121"],
        ["11", "51", "E121"],
        ["14", "64", "E121"],
    ];
    assert_eq!(problems, expected, "{records:?}");
}

/// Under explicit nulls a wildcard case after typed cases covering a Java type `T?` but for `null`
/// warns as reachable only by `null` (E121), after ones covering `String` or `Any` as unreachable
/// (E030), after `AnyRef` on `Matchable` not at all.
#[test]
fn reports_wildcard_cases_covered_but_for_null_under_explicit_nulls() {
    let tests = "object C:\n  \
                 def a() = System.getProperty(\"a\") match { case _: String => 1; case _ => 0 }\n  \
                 def b(x: Matchable) = x match { case _: AnyRef => 1; case _ => 0 }\n  \
                 def c(x: String) = x match { case _: String => 1; case _ => 0 }\n  \
                 def d(x: Any) = x match { case _: Any => 1; case _ => 0 }\n";
    let (run, records, _, _) =
        report("null-only-explicit", &["--scalac-option=-Yexplicit-nulls"], &[("C.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 3]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    let expected = [["2", "70", "E121"], ["4", "57", "E030"], ["5", "51", "E030"]];
    assert_eq!(problems, expected, "{records:?}");
}

/// A wildcard case after typed cases covering a selector type whose base classes have no class
/// deriving from all others, as an intersection of unrelated traits or `String | StringBuilder`,
/// warns as unreachable (E030), not as reachable only by `null`; one with such a class, as
/// `C1 | C2` of classes extending `A`, warns as reachable only by `null` (E121).
#[test]
fn reports_wildcard_cases_covered_on_selectors_without_one_class_as_unreachable() {
    let tests = "trait A\ntrait B\nclass C1 extends A\nclass C2 extends A\nobject C:\n  \
                 def a(x: A & B) = x match { case _: A => 1; case _ => 0 }\n  \
                 def b(x: String | StringBuilder) = x match { case _: CharSequence => 1; case _ => 0 }\n  \
                 def c(x: Some[Int] | Left[Int, Int]) = x match { case _: Product => 1; case _ => 0 }\n  \
                 def d(x: C1 | C2) = x match { case _: A => 1; case _ => 0 }\n";
    let (run, records, _, _) = report("null-only-classes", &[], &[("C.scala", tests)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 2]> =
        (records.iter().filter(|r| r[0] == "problem")).map(|r| [r[3].as_str(), r[7].as_str()]).collect();
    assert_eq!(problems, [["6", "E030"], ["7", "E030"], ["8", "E030"], ["9", "E121"]], "{records:?}");
}

/// A type test of a JDK enum, final in its class file but not in javalib, for an unrelated trait
/// is an unreachable-case error and warning; one of `AccessControlException`, final in javalib
/// but not in its class file, is neither.
#[test]
fn reports_type_tests_of_final_jdk_enums_for_unrelated_traits() {
    let test = "trait U\nobject J:\n  \
                def q(x: java.util.concurrent.TimeUnit) = x match { case _: U => 1; case _ => 0 }\n  \
                def r(x: U) = x match { case _: java.security.AccessControlException => 1; case _ => 0 }\n  \
                def s(x: java.security.AccessControlException) = x match { case _: U => 1; case _ => 0 }\n";
    let (run, records, _, _) = report("jdk-enum", &[], &[("J.scala", test)]);
    assert!(!run.status.success());
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem" && r[7] == "E030"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    assert_eq!(problems, [["warning", "3", "59", "E030"], ["error", "3", "59", "E030"]], "{records:?}");
}

/// A cast between primitive types that always fails is warned of on stderr and in the report.
#[test]
fn prints_the_warning_of_a_primitive_cast_that_always_fails() {
    let test = "object C:\n  def main(args: Array[String]): Unit =\n    \
                println(scala.util.Try(true.asInstanceOf[Int]).isFailure)\n";
    let (run, records, _, _) = report("primitive-cast", &[], &[("C.scala", test)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    let message = "conversion from Boolean to Int will always fail at runtime.";
    assert_eq!(stderr, format!("warning: {message}\n"));
    assert!(records.iter().any(|r| r[0] == "problem" && r[1] == "warning" && r[8] == message), "{records:?}");
}

/// A file refused for type errors prints the warnings of the phases that ran before, as dotty
/// prints them beside its errors (#1340).
#[test]
fn prints_the_warnings_of_a_file_refused_as_a_whole() {
    let test = "class A\nclass B\nobject Main {\n  \
                def f(x: Int) = { 1; x }\n  \
                def g(x: Any) = x match { case _: List[String] => 1; case _ => 2 }\n  \
                def h(x: A) = x match { case _: B => 1; case _ => 2 }\n}\n";
    let (run, _, out, _) = report("refused-warnings", &[], &[("Main.scala", test)]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    let unchecked = "the type test for List[String] cannot be checked at runtime \
                     because its type arguments can't be determined from Any";
    let printed = [
        "warning:4:20: A pure expression does nothing in statement position".to_owned(),
        "warning:6:31: Unreachable case".to_owned(),
        format!("warning:5:33: {unchecked}"),
        "type errors:6:31: Unreachable case".to_owned(),
    ];
    // A line is `LEVEL: FILE:LINE:COLUMN: message`, the path of FILE that of the run.
    let without_file = |l: &str| match l.split_once(": ").zip(l.split_once("Main.scala")) {
        Some(((level, _), (_, at))) => format!("{level}{at}"),
        None => l.to_owned(),
    };
    assert_eq!(stderr.lines().map(without_file).collect::<Vec<String>>(), printed, "{stderr}");
    assert!(!out.exists());
}

#[test]
fn reports_syntax_errors_in_their_file_and_errors_of_later_typings() {
    let first = "object First:\n  val n: Int = 1\n";
    let broken = "object Broken:\n  val x =\n";
    let mistyped = "object Mistyped:\n  val é: Int = \"x\"\n";
    let files = [("First.scala", first), ("Broken.scala", broken), ("Mistyped.scala", mistyped)];
    let (run, records, _, src) = report("syntax", &[], &files);
    assert!(!run.status.success());
    let errors: Vec<&Vec<String>> = records.iter().filter(|r| r[0] == "problem").collect();
    let at = |file: &str| errors.iter().find(|r| r[2] == path(&src, file)).map(|r| r[3..6].to_vec());
    assert_eq!(at("Broken.scala"), Some(vec!["2".into(), "9".into(), "24".into()]), "{records:?}");
    assert_eq!(at("Mistyped.scala"), Some(vec!["2".into(), "15".into(), "32".into()]), "{records:?}");
}

#[test]
fn ignores_wconf_rules_dotty_does_not_parse() {
    let warned = "object W:\n  def f(implicit x: Int): Int = x\n  val y: Int = f(2)\n";
    let wconf = "--scalac-option=-Wconf:cat=deprecation:w,cat=scaladoc:ws,any:e";
    let (run, records, out, _) = report("wconf-unparsed", &[wconf], &[("W.scala", warned)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<&Vec<String>> = records.iter().filter(|r| r[0] == "problem").collect();
    assert!(problems.iter().all(|r| r[1] == "warning") && problems.len() == 2, "{records:?}");
    assert!(problems[0][8].starts_with("Failed to parse `-Wconf` configuration"), "{records:?}");
    assert!(out.join("W.class").exists());
}

#[test]
fn compiles_old_syntax_under_new_syntax_and_rewrite() {
    let old = "object Old:\n  def f(x: Boolean): Int = if (x) 1 else 2\n";
    let options = ["--scalac-option=-new-syntax", "--scalac-option=-rewrite"];
    let (run, records, out, _) = report("rewrite", &options, &[("Old.scala", old)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
    assert!(out.join("Old.class").exists());
}

#[test]
fn reports_no_warning_under_nowarn() {
    let warned = "object W:\n  def f(implicit x: Int): Int = x\n  val y: Int = f(2)\n";
    let options = ["--scalac-option=-nowarn", "--scalac-option=-Werror", "--scalac-option=-Wconf:a:x"];
    let (run, records, out, _) = report("nowarn", &options, &[("W.scala", warned)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
    assert!(out.join("W.class").exists());
}

#[test]
fn refuses_warnings_under_fatal_warnings() {
    let warned = "object W:\n  def f(implicit x: Int): Int = x\n  val y: Int = f(2)\n";
    let (run, records, out, _) = report("fatal", &["--scalac-option=-Werror"], &[("W.scala", warned)]);
    assert!(!run.status.success());
    let severities: Vec<&str> = records.iter().filter(|r| r[0] == "problem").map(|r| r[1].as_str()).collect();
    assert_eq!(severities, ["warning", "error"], "{records:?}");
    assert_eq!(records.last().map(|r| r[8].as_str()), Some(lower::WERROR));
    assert!(!out.exists());
}

/// A method reference for an interface of the JDK that its class file marks `@FunctionalInterface`
/// is no warning, one for another interface is (#1544).
#[test]
fn warns_of_references_for_interfaces_not_functional() {
    let text = "import java.time.temporal.{Temporal, TemporalAdjuster}
class T:
  def next(t: Temporal): Temporal = t
  def size(s: String): Int = 1
  val adjuster: TemporalAdjuster = next
  val filter: java.nio.file.DirectoryStream.Filter[String] = _.isEmpty
  val handler: Thread.UncaughtExceptionHandler = report
  def report(t: Thread, e: Throwable): Unit = ()
  val comparable: Comparable[String] = size
";
    let (run, records, _, _) = report("functional-interfaces", &[], &[("T.scala", text)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let warnings: Vec<_> = records.iter().filter(|r| r[0] == "problem").map(|r| (&*r[3], &*r[8])).collect();
    let expected = "method size is eta-expanded even though Comparable[String] does not have the \
                    @FunctionalInterface annotation.";
    assert_eq!(warnings, [("9", expected)], "{records:?}");
}

#[test]
fn compiles_warnings_wconf_or_nowarn_silences_under_fatal_warnings() {
    let warned = "object W:\n  def f(implicit x: Int): Int = x\n  val y: Int = f(2)\n";
    let options = ["--scalac-option=-Werror", "--scalac-option=-Wconf:msg=using:s"];
    let (run, records, out, _) = report("wconf", &options, &[("W.scala", warned)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
    assert!(out.join("W.class").exists());
    let nowarn = "object N:\n  def f(implicit x: Int): Int = x\n  @annotation.nowarn val y: Int = f(2)\n";
    let (run, records, _, _) = report("nowarn-werror", &options[..1], &[("N.scala", nowarn)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
}

#[test]
fn reports_the_kind_of_a_refusal() {
    let nested = "object O { inline def f: Int = { inline def g = 1; g } }\n";
    let (run, records, _, _) = report("refusal-kind", &[], &[("A.scala", nested)]);
    assert!(!run.status.success());
    let refusals: Vec<[&str; 2]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[8].split(" at ").next().unwrap_or_default(), r[9].as_str()])
        .collect();
    assert_eq!(
        refusals,
        [["the typer does not support inline definition nested in an inline method", "gap"]],
        "{records:?}"
    );
}

/// An unchecked type test inside the expansion of a transparent macro of a library, and a type
/// pattern inside one of an inline method (#1353), warn at the outermost inline call of the unit,
/// as dotty's `nonInlined` position, and none in the quotes of the library, also for type patterns
/// (#1351).
#[test]
fn reports_unchecked_type_tests_in_library_macro_expansions_at_the_call() {
    let macros = "import scala.quoted.*\nobject Macros:\n  transparent inline def test[From, To]: From => Boolean = \
                  ${ testImpl[From, To] }\n  def testImpl[From: Type, To: Type](using Quotes): \
                  Expr[From => Boolean] =\n    '{ (from: From) => from.isInstanceOf[To] }\n  \
                  def matchImpl[A: Type](x: Expr[Any])(using Quotes): Expr[Boolean] =\n    \
                  '{ $x match { case _: A => true; case _: List[Int] => false; case _ => false } }\n  \
                  inline def ints(x: Any): Boolean = x match { case _: List[Int] => true; case _ => false }\n";
    let (run, records, lib, _) = report("macro-lib", &[], &[("Macros.scala", macros)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!records.iter().any(|r| r[0] == "problem"), "{records:?}");
    let uses = "trait Food\ncase class Mystery[A](a: A) extends Food\nobject Use:\n  \
                val isMystery = Macros.test[Food, Mystery[String]]\n  \
                def ints(x: Any) = Macros.ints(x)\n  def known(x: List[Int]) = Macros.ints(x)\n";
    let cp = lib.to_string_lossy().into_owned();
    let (run, records, _, _) = report("macro-use", &["--cp", &cp], &[("Use.scala", uses)]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let problems: Vec<[&str; 4]> = (records.iter().filter(|r| r[0] == "problem"))
        .map(|r| [r[1].as_str(), r[3].as_str(), r[4].as_str(), r[7].as_str()])
        .collect();
    let expected = [["warning", "4", "29", "E092"], ["warning", "5", "32", "E092"]];
    assert_eq!(problems, expected, "{records:?}");
}
