//! Macro implementations read from TASTy that name classes the macro VM has no code of: JDK
//! classes Scala Native's javalib lacks, and members of dotty's compiler.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `sources` into tmp/jvm-test/`name` with `options`.
fn compile(name: &str, sources: &[(&str, &str)], options: &[&str]) -> (PathBuf, Output) {
    let dir = root().join("tmp/jvm-test").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env("SCIVOLO_CACHE", dir.join("cache")).args(options).arg("-d").arg(dir.join("out"));
    for (file, code) in sources {
        std::fs::write(dir.join(file), code).expect("writing");
        command.arg(dir.join(file));
    }
    (dir, command.output().expect("running scivolo-jvm"))
}

/// Runs object `main` of the classes in `dir`/out on the JVM and gives what it prints, if there
/// is a java.
fn printed(dir: &Path, main: &str) -> Option<String> {
    printed_with(dir, "", main)
}

/// `printed` with `lib` on the class path.
fn printed_with(dir: &Path, lib: &str, main: &str) -> Option<String> {
    Command::new("java").arg("-version").output().ok()?;
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{lib}", dir.join("out").display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
    Some(String::from_utf8_lossy(&run.expect("running java").stdout).into_owned())
}

/// Checks that a call of macro `impl_`, whose body is `body`, is refused naming
/// `java.time.Duration`.
fn refuses_duration(name: &str, body: &str) {
    refuses(name, body, "java.time.Duration, which Scala Native's javalib lacks");
}

/// Checks that a call of macro `impl_`, whose body is `body`, is refused as `refusal`.
fn refuses(name: &str, body: &str, refusal: &str) {
    let lib = format!(
        "package lib\nimport java.time.Duration\nimport scala.quoted.*\nobject M:\n  \
         inline def run: Long = ${{ impl }}\n  def impl(using Quotes): Expr[Long] = Expr({body})\n"
    );
    let (lib_dir, compiled) = compile(&format!("{name}-lib"), &[("M.scala", &lib)], &[]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let code = "object U:\n  def main(args: Array[String]): Unit = println(lib.M.run)\n";
    let out = lib_dir.join("out");
    let (dir, compiled) = compile(name, &[("U.scala", code)], &["--cp", &out.to_string_lossy()]);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
    let _ = std::fs::remove_dir_all(&lib_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_running_a_jdk_class_javalib_lacks_is_refused() {
    refuses_duration("jdk-static", "Duration.ofSeconds(5).getSeconds");
}

#[test]
fn a_macro_catching_the_missing_jdk_class_is_refused() {
    refuses_duration("jdk-caught", "try Duration.ofSeconds(5).getSeconds catch case _: Throwable => -1L");
}

#[test]
fn a_macro_testing_for_a_jdk_class_javalib_lacks_is_refused() {
    refuses_duration("jdk-tested", "(List(1): Any) match { case _: Duration => 1L; case _ => 2L }");
}

/// The JDK's declarations give `Character` a `toTitleCase` javalib has no code of: dotty prints
/// `A`, the missing method is refused, not caught as an error of the macro.
#[test]
fn a_macro_catching_a_missing_jdk_member_is_refused() {
    let body = "try Character.toTitleCase('a').toLong catch case _: Throwable => -1L";
    refuses("jdk-member", body, "a member of java.lang.Character that its library lacks");
}

/// Compiles a call of `retain.`call`.isSet` of tests/macros/lib/retaintrees.jar with `options`.
fn retains(name: &str, call: &str, options: &[&str]) -> (PathBuf, Output) {
    let code = format!("object U:\n  def main(args: Array[String]): Unit = println(retain.{call}.isSet)\n");
    let jar = root().join("tests/macros/lib/retaintrees.jar");
    compile(name, &[("U.scala", &code)], &[&["--cp", &jar.to_string_lossy()], options].concat())
}

/// The quirk `enumeratum` answers the value of `-Yretain-trees`.
#[test]
fn a_macro_asking_dotty_s_context_for_retained_trees_gets_the_option() {
    for (name, options, expected) in
        [("retain-set", &["--scalac-option=-Yretain-trees"][..], "true\n"), ("retain-unset", &[], "false\n")]
    {
        let (dir, compiled) = retains(name, "RetainTrees", options);
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        if let Some(out) = printed(&dir, "U") {
            assert_eq!(out, expected);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn other_members_of_dotty_s_compiler_are_refused() {
    let other = "selection of an unknown member read from TASTy (retain.OtherOption$.isSetImpl)";
    let off = "unresolved reference read from TASTy (retain.RetainTrees$.isSetImpl)";
    for (name, call, options, refusal) in [
        ("retain-other", "OtherOption", &[][..], other),
        ("retain-off", "RetainTrees", &["--no-quirk=enumeratum"], off),
    ] {
        let (dir, compiled) = retains(name, call, options);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The macros of tests/macros/IzumiReflect.scala call members of dotty's compiler by Java
/// reflection as izumi-reflect 3.0.11 does (#1103): answered as dotty's with the quirk, refused
/// without.
#[test]
fn izumi_reflect_is_answered_by_its_quirk() {
    let lib = std::fs::read_to_string(root().join("tests/macros/IzumiReflect.scala")).expect("the macros");
    let (lib_dir, compiled) = compile("izumi-lib", &[("M.scala", &lib)], &[]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let code = "import izumi.reflect.dottyreflection.Probe.describe\nobject Ids:\n  \
                opaque type Pair[+A] = (A, A)\n  opaque type Id = Int\n  class Svc\n  \
                val svc: Svc = new Svc\n  val same: svc.type = svc\n  final val Five = 5\n\
                object U:\n  def main(args: Array[String]): Unit =\n    val local = new Ids.Svc\n    \
                println(describe[Ids.svc.type])\n    println(describe[Ids.same.type])\n    \
                println(describe[Ids.Five.type])\n    println(describe[Ids.type])\n    \
                println(describe[local.type])\n    println(describe[Ids.Id])\n    \
                println(describe[Ids.Pair])\n    println(describe[Ids.Pair[Int]])\n";
    let out = lib_dir.join("out").to_string_lossy().into_owned();

    let (dir, compiled) = compile("izumi", &[("U.scala", code)], &["--cp", &out]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let options = ["--no-quirk", "izumi-reflect", "--cp", &out];
    let (off_dir, off) = compile("izumi-off", &[("U.scala", code)], &options);
    let stderr = String::from_utf8_lossy(&off.stderr);
    assert!(!off.status.success() && stderr.contains("applyDynamic"), "{stderr}");
    let expected = "term Ids.Svc; svc\nterm Ids.svc; same\nterm 5; Five\nterm Ids; Ids\n\
                    term Ids.Svc; local\ntype true Id \ntype true Pair +T1 +T2\n\
                    applied true _ >: scala.Nothing <: [A >: scala.Nothing <: scala.Any] =>> scala.Any\n";
    if let Some(out) = printed_with(&dir, &out, "U") {
        assert_eq!(out, expected);
    }
    for dir in [lib_dir, dir, off_dir] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Reads the position of a quote of a library from a call without that library's source: its
/// offsets, line and column are those of the quote, its code is missing.
#[test]
fn a_quote_of_a_library_without_its_source_has_a_position() {
    let lib = "import scala.quoted.*\n\nobject Lib { def env[T]: String = \"env\" }\nobject M:\n  \
         inline def info(inline x: String): String = ${ impl('x) }\n  \
         def impl(x: Expr[String])(using Quotes): Expr[String] =\n    \
         import quotes.reflect.*\n    \
         def made[T: Type](e: Expr[Any]): Expr[String] = '{ Lib.env[T] + $e }\n    \
         def show(e: Expr[Any]): String =\n      val p = e.asTerm.pos\n      \
         List(p.start, p.end, p.startLine, p.startColumn, p.endColumn, p.sourceCode).mkString(\" \")\n    \
         Expr(s\"${show(x)} / ${show(made[Int](x))}\")\n";
    let (lib_dir, compiled) = compile("quote-pos-lib", &[("M.scala", lib)], &[]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    std::fs::remove_file(lib_dir.join("M.scala")).expect("the library's source");

    let out = lib_dir.join("out").to_string_lossy().into_owned();
    let code = "object U:\n  def main(args: Array[String]): Unit = println(M.info(\"a\" + 1))\n";
    let (dir, compiled) = compile("quote-pos", &[("U.scala", code)], &["--cp", &out]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if let Some(printed) = printed_with(&dir, &out, "U") {
        assert_eq!(printed, "65 72 1 55 62 Some(\"a\" + 1) / 276 291 7 55 70 None\n");
    }
    let _ = std::fs::remove_dir_all(&lib_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Reads the positions of definitions inside a library's quote and inside the quote of another
/// file filling its hole (#1251): those of their sources, as dotty gives them; the filling itself
/// is at its hole.
#[test]
fn definitions_inside_a_quote_of_a_library_have_positions() {
    let helper = "package pq\nimport scala.quoted.*\nobject H:\n  def mk(using Quotes): Expr[Int] =\n    \
                  '{ val y = 1; y + 1 }\n";
    let lib = "package pq\nimport scala.quoted.*\nobject M:\n  \
               inline def line: Int = ${ lineImpl }\n  def lineImpl(using Quotes): Expr[Int] =\n    \
               import quotes.reflect.*\n    '{ val z = 3; z }.asTerm match\n      \
               case Inlined(_, _, Block(List(d: ValDef), _)) => Expr(d.pos.startLine)\n      \
               case Block(List(d: ValDef), _) => Expr(d.pos.startLine)\n      case t => Expr(-1)\n  \
               inline def lines: String = ${ linesImpl }\n  def linesImpl(using Quotes): Expr[String] =\n    \
               import quotes.reflect.*\n    val e = '{\n      val z = 3\n      ${ H.mk } + z\n    }\n    \
               val found = collection.mutable.ListBuffer.empty[String]\n    new TreeTraverser:\n      \
               override def traverseTree(t: Tree)(owner: Symbol): Unit =\n        t match\n          \
               case d: ValDef => found += s\"${d.name} ${d.pos.startLine} ${d.pos.startColumn} ${d.pos.endColumn}\"\n          \
               case i: Inlined => found += s\"${i.pos.startLine} ${i.pos.startColumn} ${i.pos.endColumn}\"\n          \
               case _ =>\n        super.traverseTree(t)(owner)\n    \
               .traverseTree(e.asTerm)(Symbol.spliceOwner)\n    Expr(found.mkString(\", \"))\n";
    let (lib_dir, compiled) = compile("quote-defs-lib", &[("H.scala", helper), ("M.scala", lib)], &[]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let out = lib_dir.join("out").to_string_lossy().into_owned();
    let code = "object U:\n  def main(args: Array[String]): Unit =\n    println(pq.M.line)\n    \
                println(pq.M.lines)\n";
    let (dir, compiled) = compile("quote-defs", &[("U.scala", code)], &["--cp", &out]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if let Some(printed) = printed_with(&dir, &out, "U") {
        assert_eq!(printed, "6\n14 6 19, z 14 6 15, 15 9 13, 15 9 13, y 4 7 16\n");
    }
    let _ = std::fs::remove_dir_all(&lib_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Checks that `Select.overloaded(new B, "`method`", Nil, List(`arg`))` is refused as `refusal`.
fn refuses_overloaded(name: &str, method: &str, arg: &str, refusal: &str) {
    let classes = "package p\nimport scala.quoted.*\nclass A:\n  def f(x: Any): String = \"A.Any\"\n  \
         def f(x: String): String = \"A.String\"\n\
         class B extends A:\n  override def f(x: Any): String = \"B.Any\"\n  \
         def wide(x: Any): String = \"Any\"\n  def wide(x: Long): String = \"Long\"\n  \
         def many(x: Any): String = \"Any\"\n  def many(x: Int*): String = \"Int*\"\n";
    let macros = format!(
        "object M:\n  inline def call: String = ${{ impl }}\n  def impl(using Quotes): Expr[String] =\n    \
         import quotes.reflect.*\n    \
         Select.overloaded('{{ new B }}.asTerm, \"{method}\", Nil, List('{{ {arg} }}.asTerm)).asExprOf[String]\n"
    );
    let user = "package p\nobject U:\n  def main(args: Array[String]): Unit = println(M.call)\n";
    let (dir, compiled) =
        compile(name, &[("M.scala", &format!("{classes}{macros}")), ("U.scala", user)], &[]);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `B.f(Any)` is in the derived class, `A.f(String)` is as specific: dotty reports an ambiguity.
#[test]
fn overloaded_alternatives_that_draw_are_refused() {
    refuses_overloaded("overload-draw", "f", "\"s\"", "without one most specific applicable alternative");
}

/// Dotty takes `wide(Long)`, not `wide(Any)`, for an `Int`, and converts only literals.
#[test]
fn an_overloaded_argument_that_is_no_literal_is_not_widened() {
    refuses_overloaded("overload-wide", "wide", "List(1).size", "Required: Long");
}

/// `many(Any)` and `many(Int*)` are not comparable: dotty reports an ambiguity.
#[test]
fn overloaded_alternatives_with_repeated_parameters_that_draw_are_refused() {
    refuses_overloaded("overload-many", "many", "1", "without one most specific applicable alternative");
}
