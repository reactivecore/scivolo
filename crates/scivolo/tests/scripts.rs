//! `scivolo FILE` with scripts that run and scripts that are refused.

mod run_limit;

use run_limit::RUN_TIMEOUT_SECS;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GOOD: &str =
    "#!/usr/bin/env scivolo\n//> using scala 3.9.0\n@main def good(): Unit = println(\"hi\")\n";
const BAD: &str = "@main def bad(): Unit =\n  val n: Int = \"no\"\n  println(n)\n";
const WARN: &str = "@main def warn(): Unit =\n  val Some(n) = Option(1)\n  println(n)\n";
/// Prints `SCRIPT_OUTPUT` with scala-cli 1.14.0 and Scala 3.9.0 as `my-script.sc`.
const SCRIPT: &str = "#!/usr/bin/env scivolo
import scala.collection.mutable
val buf = mutable.ArrayBuffer(1)
buf += early
println(buf); println(args.toList)
val early = 5
println(getClass.getName + \" \" + scriptPath.split('/').last)
enum Color { case Red, Green }
case class P(a: Int)
extension (p: P) def twice = p.a * 2
given Ordering[P] = Ordering.by(p => -p.a)
println(Color.values.toList)
println(List(P(1), P(3)).sorted.map(_.twice))
def isEven(n: Int): Boolean = n == 0 || isOdd(n - 1)
def isOdd(n: Int): Boolean = n != 0 && isEven(n - 1)
println(isEven(10))
opaque type Id = Int
val id: Id = 3
println(new P(id).getClass.getName)
import scala.util.Try
println(Try(1 / 0).isFailure)
def boom(): Unit = throw new RuntimeException(\"boom\")
try boom() catch case e: RuntimeException =>
  println(e.getStackTrace.take(2).toList.map(f => (f.getFileName, f.getLineNumber, f.getMethodName)))
";
const SCRIPT_OUTPUT: &str = "ArrayBuffer(1, 0)
List(x, y z)
my$minusscript$_ my-script.sc
List(Red, Green)
List(6, 2)
true
my$minusscript$_$P
true
List((my-script.sc,22,boom), (my-script.sc,23,<init>))
";

struct Run {
    out: Output,
    stdout: String,
    stderr: String,
}

fn scivolo(dir: &Path, file: &str) -> Run {
    scivolo_with(dir, &[], file, &[])
}

fn scivolo_with(dir: &Path, options: &[&str], file: &str, args: &[&str]) -> Run {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (images, cache) = (PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("images"), dir.join("cache"));
    libimage::cache::share_images(&images, &cache);
    let out = Command::new(env!("CARGO_BIN_EXE_scivolo"))
        .args(options.iter().flat_map(|&o| ["-O", o]))
        .env("SCIVOLO_LIBS", root.join("ref/libs"))
        .env("SCIVOLO_CACHE", &cache)
        .env("SCIVOLO_TIMEOUT", RUN_TIMEOUT_SECS)
        .arg(dir.join(file))
        .args(args)
        .output()
        .unwrap();
    libimage::cache::share_images(&cache, &images);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    Run { out, stdout, stderr }
}

/// A new scratch directory `name/<process id>` for this run.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name).join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A script's own class is used where the overlay has one of its name for a quirk (ADR 0152).
#[test]
fn a_class_named_as_one_of_dotty_s_compiler_is_the_script_s() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("dotty-names");
    let code = "package dotty.tools.dotc.core {\n  object Contexts { def here = \"mine\" }\n}\n\
                @main def names(): Unit = println(dotty.tools.dotc.core.Contexts.here)\n";
    std::fs::write(dir.join("names.scala"), code).unwrap();

    let r = scivolo(&dir, "names.scala");
    assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("mine\n", ""));
}

#[test]
fn scripts_run_or_fail_with_their_errors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("scripts");
    let fatal = format!("//> using options -Werror\n{WARN}");
    let unused = "def one(): Int = 1\n@main def unused(): Unit =\n  one()\n  println(1)\n";
    let refused = "def f(x: Any) = x match { case Nope(y) => y }\n";
    let directive = format!("//> using resourceDir res\n{GOOD}");
    let three = GOOD.replace("using scala 3.9.0", "using scala 3");
    let old = GOOD.replace("using scala 3.9.0", "using scala 3.3");
    let release = GOOD.replace("3.9.0\n", "3.9.0\n//> using options -release:17 -explain-types\n");
    let clamp = "@main def clamp(): Unit = println(Math.clamp(5L, 1, 3))\n";
    let files = [
        ("good.scala", GOOD),
        ("bad.scala", BAD),
        ("warn.scala", WARN),
        ("fatal.scala", &fatal),
        ("unused.scala", unused),
        ("refused.scala", refused),
        ("directive.scala", &directive),
        ("three.scala", &three),
        ("old.scala", &old),
        ("release.scala", &release),
        ("clamp.scala", clamp),
        ("my-script.sc", SCRIPT),
        ("bad.sc", "println(1)\nval n: Int = \"no\"\n"),
        ("refused.sc", "nope.x\n@main def m() = ()\n"),
    ];
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let fails = |options: &[&str], file: &str, error: &str| {
        let r = scivolo_with(&dir, options, file, &[]);
        assert_eq!((r.out.status.code(), r.stdout.as_str()), (Some(1), ""), "{file}: {}", r.stderr);
        assert!(r.stderr.contains(error), "{file}: {}", r.stderr);
    };

    for file in ["good.scala", "three.scala", "release.scala"] {
        let r = scivolo(&dir, file);
        assert!(r.out.status.success(), "{file}: {}", r.stderr);
        assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("hi\n", ""), "{file}");
    }

    for _cached in [false, true] {
        let r = scivolo_with(&dir, &[], "my-script.sc", &["x", "y z"]);
        assert_eq!((r.stdout.as_str(), r.stderr.as_str()), (SCRIPT_OUTPUT, ""));
    }
    fails(&[], "bad.sc", "2 |val n: Int = \"no\"\n  |             ^^^^\n");
    fails(&[], "bad.sc", "1 error found\nscivolo: ");
    fails(&[], "refused.sc", "method m cannot be a main method since it cannot be accessed statically");

    for _again in [false, true] {
        fails(&[], "bad.scala", "1 error found\nscivolo: ");
        fails(&[], "bad.scala", "bad.scala: type errors\n");
    }
    fails(&[], "refused.scala", "refused.scala: the typer does not support ");
    fails(&[], "refused.scala", " at 1:");
    fails(&[], "directive.scala", "directive.scala: the typer does not support `//> using resourceDir`\n");
    fails(&[], "old.scala", "old.scala: the typer does not support `//> using scala 3.3`\n");

    let r = scivolo_with(&dir, &["-release:21"], "clamp.scala", &[]);
    assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("3\n", ""));
    fails(&["-release:20"], "clamp.scala", "value clamp is not a member of object Math");

    let r = scivolo(&dir, "warn.scala");
    assert!(r.out.status.success(), "{}", r.stderr);
    assert!(r.stderr.ends_with("1 warning found\n"), "{}", r.stderr);
    assert_eq!(r.stdout, "1\n");

    let r = scivolo_with(&dir, &["-Wnonunit-statement"], "unused.scala", &[]);
    assert!(r.stderr.contains("unused value of type Int"), "{}", r.stderr);
    assert_eq!(r.stdout, "1\n");

    let r = scivolo_with(&dir, &["-nowarn"], "warn.scala", &[]);
    assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("1\n", ""));

    let silent = [
        "-deprecation",
        "-feature",
        "-Werror",
        "-Xfatal-warnings",
        "-Ydebug",
        "-Xignore-scala2-macros",
        "-language:adhocExtensions",
    ];
    for option in silent {
        let r = scivolo_with(&dir, &[option], "good.scala", &[]);
        assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("hi\n", ""), "{option}");
    }

    let r = scivolo_with(&dir, &["-Ykind-projector"], "good.scala", &[]);
    let deprecated = "Option -Ykind-projector is deprecated: Use -Xkind-projector instead.";
    assert!(r.stderr.contains(deprecated), "{}", r.stderr);
    assert_eq!(r.stdout, "hi\n");

    let werror = "warnings can be incurred under -Werror\n";
    fails(&["-Werror"], "warn.scala", "1 warning found\nscivolo: ");
    fails(&["-Werror"], "warn.scala", werror);
    fails(&[], "fatal.scala", werror);
    fails(&["-Wconf:any:e"], "warn.scala", lower::WCONF_ERROR);

    for option in ["-Wfoo", "-Yfuture-lazy-vals"] {
        let r = scivolo_with(&dir, &[option], "good.scala", &[]);
        assert!(r.stderr.contains(&format!("bad option '{option}' was ignored")), "{}", r.stderr);
        assert_eq!(r.stdout, "hi\n");
        fails(&["-Werror", option], "good.scala", werror);
    }
    fails(&["-Xprint:typer"], "good.scala", "the typer does not support option `-Xprint:typer`\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn explicit_nulls_scripts_compile() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("explicit-nulls");
    let text = "//> using options -Yexplicit-nulls
def len(s: String | Null): Int = if s == null then -1 else s.length
def first(x: Any): String = x match
  case null => \"null\"
  case s: String => s.substring(0, 1).nn
  case _ => \"?\"
@main def nulls(): Unit =
  val sub = \"abc\".substring(1)
  val t: String = if sub != null then sub else \"\"
  println(t)
  println(len(null))
  println(first(null) + first(\"xyz\"))
  println(System.getProperty(\"no.such.property\") == null)
";
    std::fs::write(dir.join("nulls.scala"), text).unwrap();
    let r = scivolo(&dir, "nulls.scala");
    assert!(r.out.status.success(), "{}", r.stderr);
    assert_eq!((r.stdout.as_str(), r.stderr.as_str()), ("bc\n-1\nnullx\ntrue\n", ""));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn shutdown_hooks_run_after_main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("hooks");
    let hook = "@main def hook(): Unit =\n  Runtime.getRuntime.addShutdownHook(new Thread(() => println(\"hook\")))\n  println(\"main\")\n";
    std::fs::write(dir.join("hook.scala"), hook).unwrap();
    let r = scivolo(&dir, "hook.scala");
    assert!(r.out.status.success(), "{}", r.stderr);
    assert_eq!(r.stdout, "main\nhook\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `Try` around `Method.invoke` of a method the VM refuses does not catch the refusal, nor
/// `InvocationTargetException` hide it; the JVM prints `public native int …hashCode()`.
#[test]
fn a_reflective_call_keeps_the_vms_refusal() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("reflective-refusal");
    let script = "class R { def shown(): String = classOf[Object].getMethod(\"hashCode\").toString }
@main def refused(): Unit =
  println(scala.util.Try(classOf[R].getMethod(\"shown\").invoke(new R)).getOrElse(\"caught\"))
";
    std::fs::write(dir.join("refused.scala"), script).unwrap();
    let r = scivolo(&dir, "refused.scala");
    assert!(!r.out.status.success() && !r.stdout.contains("caught"), "{}{}", r.stdout, r.stderr);
    assert!(r.stderr.contains("Method.toString of java.lang.Object.hashCode"), "{}", r.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An exception thrown out of a Scala function C calls stops the run with SIGABRT and no core.
#[test]
fn an_exception_escaping_a_c_callback_stops_without_a_core_dump() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("callback-throw");
    let script = "import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*
@extern object sort:
  def qsort(data: Ptr[CInt], count: CSize, size: CSize, order: CFuncPtr2[Ptr[CInt], Ptr[CInt], CInt]): Unit = extern
@main def throwing(): Unit =
  val data = stackalloc[CInt](2)
  val order: CFuncPtr2[Ptr[CInt], Ptr[CInt], CInt] = (_: Ptr[CInt], _: Ptr[CInt]) => throw new RuntimeException(\"boom\")
  sort.qsort(data, 2.toUSize, 4.toUSize, order)
";
    std::fs::write(dir.join("throwing.scala"), script).unwrap();
    let r = scivolo(&dir, "throwing.scala");
    assert_eq!(r.out.status.signal(), Some(libc::SIGABRT), "{}", r.stderr);
    assert!(!r.out.status.core_dumped(), "a core dump of the heap's reserved memory: {}", r.stderr);
    assert!(
        r.stderr.contains("exception escaped a C callback: java.lang.RuntimeException: boom"),
        "{}",
        r.stderr
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_endless_wait_ends_the_run_as_a_deadlock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("deadlock");
    let text = "object hang:
  def main(args: Array[String]): Unit =
    val lock = new Object
    println(\"waiting\")
    try lock.synchronized(lock.wait())
    catch case e: Throwable => println(\"caught \" + e)
    finally println(\"finally\")
    println(\"after\")
";
    std::fs::write(dir.join("hang.scala"), text).unwrap();
    let r = scivolo(&dir, "hang.scala");
    assert_eq!((r.stdout.as_str(), r.out.status.code()), ("waiting\n", Some(1)), "{}", r.stderr);
    assert!(r.stderr.ends_with("scivolo: deadlock: every thread waits forever\n"), "{}", r.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_static_call_javalib_lacks_is_refused_before_main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch("missing-member");
    let text =
        "@main def r03(): Unit =\n  println(\"before\")\n  println(Character.getNumericValue('\u{2167}'))\n";
    std::fs::write(dir.join("r03.scala"), text).unwrap();
    let r = scivolo(&dir, "r03.scala");
    assert!(!r.out.status.success());
    assert_eq!(r.stdout, "");
    assert!(r.stderr.contains("getNumericValue"), "{}", r.stderr);

    let untaken = "import scala.scalanative.meta.LinktimeInfo
@main def windows(): Unit =
  if LinktimeInfo.isWindows then println(Character.getNumericValue('x'))
  println(\"ok\")
";
    std::fs::write(dir.join("windows.scala"), untaken).unwrap();
    let r = scivolo(&dir, "windows.scala");
    assert_eq!(r.stdout, "ok\n", "{}", r.stderr);

    let order = "import scala.annotation.static
class A
object A:
  @static val a = { println(\"A\"); 1 }
class B
object B:
  @static val b = { println(\"B\"); 2 }
object order:
  def main(args: Array[String]): Unit =
    println(\"start\")
    println(B.b + A.a)
";
    std::fs::write(dir.join("order.scala"), order).unwrap();
    let r = scivolo(&dir, "order.scala");
    assert_eq!(r.stdout, "A\nB\nstart\n3\n", "{}", r.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Calls of the JDK methods whose parameters javalib declares without the JDK's wildcards, as
/// `String.join(",", list)` of a `java.util.List[String]`.
#[test]
fn javalib_methods_take_the_jdks_wildcards() {
    prints_its_check_file("javalibwildcards");
}

/// Calls of JDK members whose declarations in javalib differ in more than wildcards or that
/// javalib makes private, as `Stream.of(1, 2)`, `new ArrayList[CharSequence](strings)`,
/// `TreeMap[String, String]()` and `Collections.max(dogs)`, and a function of `Object` passed to
/// `Optional.of(1).map`.
#[test]
fn javalib_members_have_the_jdks_types() {
    prints_its_check_file("jdkcalls");
}

/// `System.in`, `out` and `err`, methods in javalib, are fields that `System.setOut` replaces:
/// `import System.out.println`, `System.out.type`.
#[test]
fn system_streams_are_stable_fields() {
    prints_its_check_file("systemstreams");
}

/// Checks that program `name` of tests/jvm, run as a script, prints its check file.
fn prints_its_check_file(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !typer::dump::library_jars(&root.join("ref/libs"))[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = scratch(name);
    let (program, script) = (root.join("tests/jvm").join(name).join(name), format!("{name}.scala"));
    std::fs::copy(program.with_extension("scala"), dir.join(&script)).unwrap();
    let r = scivolo(&dir, &script);
    let expected = std::fs::read_to_string(program.with_extension("check")).unwrap();
    assert_eq!((r.stdout.as_str(), r.stderr.as_str()), (expected.as_str(), ""));
    std::fs::remove_dir_all(&dir).unwrap();
}
