//! Macros that take the classes of their class path apart through `quotes.reflect`, compiled into
//! a library and called from a program against it; their answers are dotty's.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Source files, each by name and text.
type Files<'a> = &'a [(&'a str, &'a str)];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `lib`, files named and written as given, into tmp/jvm-test/`name`/lib, then
/// `object Use`, which prints `call`, against it, and gives what `Use` prints; `None` without
/// java.
fn printed(name: &str, lib: &[(&str, &str)], call: &str) -> Option<String> {
    printed_beside(name, lib, "", call)
}

/// `printed` with the definitions `defs` beside `object Use`.
fn printed_beside(name: &str, lib: &[(&str, &str)], defs: &str, call: &str) -> Option<String> {
    printed_with(name, (lib, &[]), defs, call)
}

/// `printed_beside` with the files `files.1`, named and written as given, compiled with `Use`
/// against library `files.0`.
fn printed_with(name: &str, files: (Files<'_>, Files<'_>), defs: &str, call: &str) -> Option<String> {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let dir = root().join("tmp/jvm-test").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let code = format!("{defs}object Use {{ def main(args: Array[String]): Unit = println({call}) }}\n");
    let lib_files = written(&dir.join("src-lib"), files.0);
    let uses = [files.1, &[("Use.scala", code.as_str())]].concat();
    let use_files = written(&dir.join("src"), &uses);
    let (lib_out, out) = (dir.join("lib"), dir.join("out"));
    let compiled = compile(&[], &lib_out, &lib_files);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let compiled = compile(&["--cp".as_ref(), lib_out.as_os_str()], &out, &use_files);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let printed = run_use(&[&out, &lib_out]);
    let _ = std::fs::remove_dir_all(&dir);
    Some(printed)
}

/// Compiles `files`, named and written as given, and `object Use`, which prints `call`, in one
/// run into tmp/jvm-test/`name`, the files calling macros of the others after them, and gives
/// what `Use` prints, or the compile's errors if it fails; `None` without java.
fn printed_in_one_run(name: &str, files: &[(&str, &str)], call: &str) -> Option<Result<String, String>> {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let dir = root().join("tmp/jvm-test").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let code = format!("object Use {{ def main(args: Array[String]): Unit = println({call}) }}\n");
    let sources = written(&dir.join("src"), &[files, &[("Use.scala", code.as_str())]].concat());
    let out = dir.join("out");
    let compiled = compile(&[], &out, &sources);
    let printed = match compiled.status.success() {
        true => Ok(run_use(&[&out])),
        false => Err(String::from_utf8_lossy(&compiled.stderr).into_owned()),
    };
    let _ = std::fs::remove_dir_all(&dir);
    Some(printed)
}

/// Writes `files`, named and written as given, into `dir` and gives their paths.
fn written(dir: &Path, files: &[(&str, &str)]) -> Vec<PathBuf> {
    std::fs::create_dir_all(dir).expect("a directory");
    let write = |(file, text): &(&str, &str)| {
        let path = dir.join(file);
        std::fs::write(&path, text).expect("writing a source");
        path
    };
    files.iter().map(write).collect()
}

/// Runs `Use` on the class path of `dirs` and the Scala library and gives what it prints.
fn run_use(dirs: &[&Path]) -> String {
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let mut classpath: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
    classpath.push(library.display().to_string());
    let classpath = classpath.join(":");
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8_lossy(&run.stdout).into_owned()
}

/// Runs scivolo-jvm with options `args` on `files` into `out`.
fn compile(args: &[&std::ffi::OsStr], out: &Path, files: &[PathBuf]) -> std::process::Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.args(args).arg("-d").arg(out).args(files);
    run.output().expect("running scivolo-jvm")
}

/// The type of a generic method of a class read from TASTy refers to its type parameter as a
/// `ParamRef` whose binder is the method's `PolyType`, `List[A]` is `immutable.List[A]` and a
/// repeated parameter `<repeated>[A]`, as in dotty (#1016).
#[test]
fn generic_method_types_from_tasty_refer_to_their_parameters() {
    let lib = "package lib
import scala.quoted.*
class C:
  def f[A](x: A, l: List[A]): A = x
  def g[A](xs: A*): Int = xs.size
object M:
  inline def poly: String = ${ polyImpl }
  def polyImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[C]
    val r1 = c.memberType(c.typeSymbol.methodMember(\"f\").head) match
      case p @ PolyType(_, _, MethodType(_, List(x, l), _)) =>
        val pr = x.asInstanceOf[ParamRef]
        s\"${x =:= p.param(0)} ${l.typeSymbol.fullName} ${pr.binder == p} ${pr.show} ${l.show}\"
    val r2 = c.memberType(c.typeSymbol.methodMember(\"g\").head) match
      case PolyType(_, _, MethodType(_, List(xs), _)) => s\"${xs.show} ${xs.typeSymbol.fullName}\"
    Expr(r1 + \" | \" + r2)
";
    if let Some(out) = printed("macro-generic-method", &[("P.scala", lib)], "lib.M.poly") {
        let dotty = "true scala.collection.immutable.List true A scala.collection.immutable.List[A] | _* scala.<repeated>\n";
        assert_eq!(out, dotty);
    }
}

/// A `ParamRef`'s binder stays its lambda type once the macro has seen a substituted copy of
/// it or of a lambda type inside it, and `List[?]` is `immutable.List[?]`, as in dotty.
#[test]
fn param_refs_keep_their_binder_after_substitutions() {
    let lib = "package lib
import scala.quoted.*
class C:
  def h[A](x: A)(using y: List[A]): x.type = x
  def dg[A](x: A)(y: x.type): A = x
  def w(l: List[?]): Unit = ()
object M:
  inline def poly: String = ${ polyImpl }
  def polyImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[C]
    def mt(n: String) = c.memberType(c.typeSymbol.methodMember(n).head)
    val r1 = mt(\"h\") match
      case p @ PolyType(_, _, MethodType(_, List(x), _)) =>
        val q = p.substituteTypes(List(TypeRepr.of[List[Int]].typeSymbol), List(TypeRepr.of[Vector]))
        val MethodType(_, List(qx), _) = q.asInstanceOf[PolyType].resType: @unchecked
        s\"${q.show} ${x.asInstanceOf[ParamRef].binder == p} ${qx.asInstanceOf[ParamRef].binder == q} ${x == qx}\"
    val r2 = mt(\"dg\") match
      case p @ PolyType(_, _, m1 @ MethodType(_, _, MethodType(_, List(y), _))) =>
        val inst = p.appliedTo(TypeRepr.of[Int])
        s\"${inst.show} ${y.asInstanceOf[ParamRef].binder == m1}\"
    Expr(List(r1, r2, mt(\"w\").show).mkString(\"\\n\"))
";
    if let Some(out) = printed("macro-param-binders", &[("P.scala", lib)], "lib.M.poly") {
        let dotty = "[A _ >: scala.Nothing <: scala.Any](x: A)(y: scala.collection.immutable.Vector[A])x true true false
(x: scala.Int)(y: x)scala.Int true
(l: scala.collection.immutable.List[_ >: scala.Nothing <: scala.Any])scala.Unit
";
        assert_eq!(out, dotty);
    }
}

/// A Java enum and its constants have `Flags.Enum`, from javalib's TASTy and from a Java source, as
/// in dotty (#1017).
#[test]
fn java_enums_have_the_enum_flag() {
    let lib = "package lib
import scala.quoted.*
object N:
  inline def enumFlags: String = ${ enumFlagsImpl }
  def enumFlagsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val types = List(
      TypeRepr.of[java.util.concurrent.TimeUnit],
      TypeRepr.of[je.Color],
      TypeRepr.of[String],
      TypeRepr.of[java.lang.Enum[?]]
    )
    val classes = types.map(_.typeSymbol)
    val values = List(classes(0).companionModule.declaredField(\"SECONDS\"), classes(1).companionModule.declaredField(\"RED\"))
    Expr((classes ++ values).map(_.flags.is(Flags.Enum)).mkString(\" \"))
";
    let color = "package je;\n\npublic enum Color { RED, GREEN }\n";
    let lib = [("J.scala", lib), ("Color.java", color)];
    if let Some(out) = printed("macro-java-enum", &lib, "lib.N.enumFlags") {
        assert_eq!(out, "true true false false true true\n");
    }
}

/// The constants of a Java enum of the run's Java sources are `StableRealizable`, as dotty's
/// `JavaEnumValue`; those of the JDK's enums, read from class files, are not.
#[test]
fn java_enum_constants_of_java_sources_are_stable() {
    let lib = "package lib
import scala.quoted.*
enum E:
  case X
object Ob
object N:
  inline def stable: String = ${ stableImpl }
  def stableImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[E.X.type].termSymbol.flags & TypeRepr.of[Ob.type].termSymbol.flags
    def const(c: String, n: String) = Symbol.requiredClass(c).companionModule.declaredField(n)
    val consts = List(
      const(\"java.util.concurrent.TimeUnit\", \"SECONDS\"),
      const(\"java.time.DayOfWeek\", \"MONDAY\"),
      const(\"je.Color\", \"RED\")
    )
    Expr(s.show + \" \" + consts.map(_.flags.is(s)).mkString(\" \"))
";
    let color = "package je;\n\npublic enum Color { RED, GREEN }\n";
    let files: (Files<'_>, Files<'_>) = (&[("J.scala", lib)], &[("Color.java", color)]);
    if let Some(out) = printed_with("macro-java-enum-stable", files, "", "lib.N.stable") {
        assert_eq!(out, "Flags.StableRealizable false false true\n");
    }
}

/// `Flags.show` of the values, parameters and methods a macro argument names, from source and
/// TASTy, gives dotty's flags: `ParamAccessor` of class parameters, `StableRealizable` of objects
/// and enum values (#1005, zio-test's `assertTrue`).
#[test]
fn flags_show_of_values_and_methods() {
    let lib = "package lib
import scala.quoted.*
object M:
  inline def flagsOf(inline x: Any): String = ${ flagsImpl('x) }
  def flagsImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val out = collection.mutable.ListBuffer[String]()
    new TreeTraverser {
      override def traverseTree(t: Tree)(owner: Symbol): Unit =
        t match
          case _: Ident | _: Select => out += s\"${t.symbol.name} [${t.symbol.flags.show}]\"
          case _ =>
        super.traverseTree(t)(owner)
    }.traverseTree(x.asTerm)(Symbol.spliceOwner)
    Expr(out.mkString(\"\\n\"))
";
    let defs = "case class State(count: Long, buckets: List[(Double, Long)])
class Plain(a: Int, val b: Int):
  val c = 1
  var d = 2
  lazy val e = 3
  def f(x: Int) = x + a
object Ob:
  val h = 1
enum E:
  case X
";
    let call = "{
  val state = State(1L, List((1.0, 1L)))
  var mv = 1
  lazy val lz = 2
  val p = Plain(1, 2)
  lib.M.flagsOf((state.buckets.exists(t => t._2 > 0L), mv, lz, Ob.h, Ob, E.X, p.b, p.c, p.d, p.e, p.f(1), Nil))
}";
    if let Some(out) = printed_beside("macro-flags-show", &[("M.scala", lib)], defs, call) {
        let dotty = "apply [Flags.Method | Flags.Synthetic]
Tuple12 [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable | Flags.Synthetic]
exists [Flags.Final | Flags.Method | Flags.Override]
buckets [Flags.CaseAccessor | Flags.ParamAccessor]
state []
> [Flags.Deferred | Flags.Method]
_2 [Flags.CaseAccessor | Flags.ParamAccessor]
t [Flags.Param]
$anonfun [Flags.Artifact | Flags.Method | Flags.Synthetic]
mv [Flags.Mutable]
lz [Flags.Lazy]
h []
Ob [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
Ob [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
X [Flags.Case | Flags.Enum | Flags.JavaStatic | Flags.StableRealizable]
E [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable | Flags.Synthetic]
b [Flags.ParamAccessor]
p []
c []
p []
d [Flags.Mutable]
p []
e [Flags.Lazy]
p []
f [Flags.Method]
p []
Nil []
";
        assert_eq!(out, dotty);
    }
}

/// `Flags.show` of the constructors of Scala classes, read from source and TASTy, gives dotty's
/// flags: the primary constructor is `StableRealizable` if constructing the class runs no code of
/// it or, but for a trait, of its base classes (#1447).
#[test]
fn flags_show_of_constructors() {
    let mac = "package lib
import scala.quoted.*
object M:
  inline def ctors[T]: String = ${ ctorsImpl[T] }
  def ctorsImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[T].typeSymbol
    val second = c.declarations.filter(s => s.isClassConstructor && s != c.primaryConstructor)
    Expr((c.primaryConstructor :: second).map(_.flags.show).mkString(\"; \"))
";
    let classes = "class Params(val name: String, x: Int = 3)
class Init(val name: String) { println(name) }
class Field { val x = 1 }
class LazyField { lazy val x = 1 }
class Method { def x = 1; type T = Int; import scala.math.* }
class Inner { object O }
abstract class Abs { val x: Int }
class Second(x: Int) { def this() = this(1) }
class Hidden private (x: Int)
class Child extends Params(\"a\")
class ChildField extends Field
class ChildLater extends Later
trait Tr { def f = 1 }
trait TrField { val x = 1 }
trait TrChild extends TrField
class WithTr extends Tr
class WithTrField extends TrField
case class Cc(a: Int)
class Later { println(3) }
";
    let method = "Flags.Method";
    let stable = "Flags.Method | Flags.StableRealizable";
    let dotty = [
        ("Params", stable),
        ("Init", method),
        ("Field", method),
        ("LazyField", method),
        ("Method", stable),
        ("Inner", method),
        ("Abs", stable),
        ("Second", "Flags.Method | Flags.StableRealizable; Flags.Method"),
        ("Hidden", "Flags.Method | Flags.Private | Flags.StableRealizable"),
        ("Child", method),
        ("ChildField", method),
        ("ChildLater", method),
        ("Tr", stable),
        ("TrField", method),
        ("TrChild", stable),
        ("WithTr", stable),
        ("WithTrField", method),
        ("Cc", stable),
        ("Later", method),
    ];
    let (mut calls, mut expected) = (Vec::new(), String::new());
    for prefix in ["", "lib."] {
        for (class, flags) in dotty {
            calls.push(format!("\"{prefix}{class}: \" + lib.M.ctors[{prefix}{class}]"));
            expected += &format!("{prefix}{class}: {flags}\n");
        }
    }
    let call = format!("List({}).mkString(\"\\n\")", calls.join(", "));
    let tasty = format!("package lib\n{classes}");
    let lib = [("M.scala", mac), ("C.scala", &tasty)];
    if let Some(out) = printed_beside("macro-flags-constructors", &lib, classes, &call) {
        assert_eq!(out, expected);
    }
}

/// Macros that show the flags of the symbols their argument names by full name, of `$isInstanceOf$`
/// and `$asInstanceOf$` of `Any`, and of the declarations of a class but its constructor.
const FULL_FLAGS: &str = "package lib
import scala.quoted.*
object M:
  inline def flagsOf(inline x: Any): String = ${ flagsImpl('x) }
  def flagsImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val out = collection.mutable.ListBuffer[String]()
    new TreeTraverser {
      override def traverseTree(t: Tree)(owner: Symbol): Unit =
        t match
          case _: Ident | _: Select => out += s\"${t.symbol.fullName} [${t.symbol.flags.show}]\"
          case _ =>
        super.traverseTree(t)(owner)
    }.traverseTree(x.asTerm)(Symbol.spliceOwner)
    Expr(out.mkString(\"\\n\"))
  inline def anyFlags: String = ${ anyImpl }
  def anyImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val ms = List(\"$isInstanceOf$\", \"$asInstanceOf$\").flatMap(defn.AnyClass.methodMember)
    Expr(ms.map(m => s\"${m.name} [${m.flags.show}]\").mkString(\"\\n\"))
  inline def declFlags[T]: String = ${ declImpl[T] }
  def declImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val ds = TypeRepr.of[T].typeSymbol.declarations.filter(d => d.isTerm && !d.isClassConstructor)
    Expr(ds.map(d => s\"${d.name} [${d.flags.show}]\").mkString(\"\\n\"))
";

/// `Flags.show` gives dotty's flags: none but `Method` of an `abstract override` method, from
/// source and TASTy, no `Deferred` of the setter of a `var` class parameter from TASTy,
/// `Synthetic` of `$isInstanceOf$` and `$asInstanceOf$`, and `StableRealizable` of a value that
/// the run's trees use as a path (an import prefix, `x.type`) in any file, but not of one only
/// the library's do (#1005).
#[test]
fn flags_show_of_paths_overrides_and_setters() {
    let defs = "package lib
trait Stack:
  def push(x: Int): Int = x
trait Logging extends Stack:
  abstract override def push(x: Int): Int = super.push(x)
object Lg extends Stack with Logging
class K(var c: Int)
object LibPaths:
  val pathVal = new K(1)
  val sing: pathVal.type = pathVal
  val used = new K(2)
";
    let paths = "object Paths:
  val pathVal = new lib.K(1)
  val sing: pathVal.type = pathVal
  val imported = new lib.K(2)
  val other = new lib.K(3)
  lazy val lz = new lib.K(4)
  def useLz(x: lz.type): Int = 1
";
    let beside = "trait SrcStack:
  def push(x: Int): Int = x
trait SrcLogging extends SrcStack:
  abstract override def push(x: Int): Int = super.push(x)
object SrcLg extends SrcStack with SrcLogging
object UsePaths:
  val u: lib.LibPaths.used.type = lib.LibPaths.used
";
    let call = "{
  import Paths.imported.c
  lib.M.flagsOf((lib.Lg.push(1), SrcLg.push(1), lib.LibPaths.used, lib.LibPaths.pathVal, Paths.pathVal,
    Paths.imported, Paths.other, Paths.lz)) + \"\\n\" + lib.M.anyFlags + \"\\n\" + lib.M.declFlags[lib.K]
}";
    let files: (Files<'_>, Files<'_>) =
        (&[("M.scala", FULL_FLAGS), ("D.scala", defs)], &[("P.scala", paths)]);
    if let Some(out) = printed_with("macro-flags-paths", files, beside, call) {
        let dotty = "scala.Tuple8$.apply [Flags.Method | Flags.Synthetic]
scala.Tuple8 [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable | Flags.Synthetic]
lib.Logging.push [Flags.Method]
lib.Lg [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
lib [Flags.Final | Flags.JavaDefined | Flags.Lazy | Flags.Module | Flags.Package | Flags.StableRealizable]
SrcLogging.push [Flags.Method]
SrcLg [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
lib.LibPaths$.used [Flags.StableRealizable]
lib.LibPaths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
lib [Flags.Final | Flags.JavaDefined | Flags.Lazy | Flags.Module | Flags.Package | Flags.StableRealizable]
lib.LibPaths$.pathVal []
lib.LibPaths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
lib [Flags.Final | Flags.JavaDefined | Flags.Lazy | Flags.Module | Flags.Package | Flags.StableRealizable]
Paths$.pathVal [Flags.StableRealizable]
Paths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
Paths$.imported [Flags.StableRealizable]
Paths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
Paths$.other []
Paths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
Paths$.lz [Flags.Lazy | Flags.StableRealizable]
Paths [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
$isInstanceOf$ [Flags.Artifact | Flags.Final | Flags.Method | Flags.Synthetic]
$asInstanceOf$ [Flags.Artifact | Flags.Final | Flags.Method | Flags.StableRealizable | Flags.Synthetic]
c [Flags.Mutable | Flags.ParamAccessor]
c_= [Flags.FieldAccessor | Flags.Method | Flags.Mutable | Flags.ParamAccessor]
";
        assert_eq!(out, dotty);
    }
}

/// Called from a file suspended for the macros of its run, `Flags.show` gives an object in an
/// object of an earlier run's file `JavaStatic`, as dotty's back end flags it in that run, and is
/// refused for a value whose use as a path only the earlier run saw, whose `StableRealizable`
/// dotty shows (`Paths$.pathVal [Flags.StableRealizable]`).
#[test]
fn flags_show_of_definitions_of_an_earlier_run() {
    let defs = "class K(var c: Int)
object Paths:
  val pathVal = new K(1)
  val sing: pathVal.type = pathVal
object Col:
  object Rgb
given Ordering[K] with
  def compare(a: K, b: K) = 0
";
    let files = [("M.scala", FULL_FLAGS), ("D.scala", defs)];
    let call = "lib.M.flagsOf((Col.Rgb, summon[Ordering[K]]))";
    if let Some(out) = printed_in_one_run("macro-flags-earlier-run", &files, call) {
        let dotty = "scala.Tuple2$.apply [Flags.Method | Flags.Synthetic]
scala.Tuple2 [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable | Flags.Synthetic]
Col$.Rgb [Flags.Final | Flags.JavaStatic | Flags.Lazy | Flags.Module | Flags.StableRealizable]
Col [Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable]
D$package$.given_Ordering_K [Flags.Final | Flags.Given | Flags.JavaStatic | Flags.Lazy | Flags.Module | Flags.StableRealizable]
";
        assert_eq!(out, Ok(dotty.to_owned()));
    }
    let refused = printed_in_one_run("macro-flags-earlier-path", &files, "lib.M.flagsOf(Paths.pathVal)");
    if let Some(out) = refused {
        let err = out.expect_err("Flags.show of Paths.pathVal refused");
        assert!(err.contains("Flags.show of a symbol whose flags the frontend does not know"), "{err}");
    }
}

/// `Flags.show` of a value that a method body of another file uses as a path gives its
/// `StableRealizable` in one process, as dotty does, and is refused where that file is another
/// process's (`--processes 2`), whose bodies go untyped; a local value's is known there too.
#[test]
fn flags_show_of_paths_in_bodies_of_other_file_groups() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let dir = root().join("tmp/jvm-test").join(format!("macro-flags-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let lib = written(&dir.join("src-lib"), &[("M.scala", FULL_FLAGS)]);
    let compiled = compile(&[], &dir.join("lib"), &lib);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let paths = "object Paths:\n  val pathVal = new Object\n  def g: Object =\n    val s: pathVal.type = pathVal\n    s\n";
    let call = "object Use { def main(args: Array[String]): Unit = println(lib.M.flagsOf(Paths.pathVal)) }\n";
    let sources = written(&dir.join("src"), &[("P.scala", paths), ("Use.scala", call)]);
    let cp = dir.join("lib");
    let compiled = compile(&["--cp".as_ref(), cp.as_os_str()], &dir.join("out"), &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let printed = run_use(&[&dir.join("out"), &cp]);
    assert_eq!(printed, "Paths$.pathVal [Flags.StableRealizable]\n");
    let args = ["--cp".as_ref(), cp.as_os_str(), "--processes".as_ref(), "2".as_ref()];
    let compiled = compile(&args, &dir.join("out-2"), &sources);
    let err = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && err.contains("flags the frontend does not know"), "{err}");

    let local = "object Use { def main(args: Array[String]): Unit = { val loc = Paths.pathVal; println(lib.M.flagsOf(loc)) } }\n";
    let sources = written(&dir.join("src-local"), &[("P.scala", paths), ("Use.scala", local)]);
    let one = compile(&["--cp".as_ref(), cp.as_os_str()], &dir.join("out-local"), &sources);
    assert!(one.status.success(), "{}", String::from_utf8_lossy(&one.stderr));
    let two = compile(&args, &dir.join("out-local-2"), &sources);
    assert!(two.status.success(), "{}", String::from_utf8_lossy(&two.stderr));
    let printed = run_use(&[&dir.join("out-local-2"), &cp]);
    assert_eq!(printed, run_use(&[&dir.join("out-local"), &cp]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A type argument inferred from the result of a dependent given of a library, `Not[v.Res]`
/// with `v` an implicit argument, refers to the member `R` that the applied type alias of the
/// argument's type refines, and `Expr.show` prints it as dotty does (#1004, refined's
/// `notValidate` under ScalaTest's `assert`).
#[test]
fn members_of_skolems_refined_through_applied_aliases() {
    let lib = "package lib
import scala.quoted.*
object S:
  inline def show(inline x: Any): String = ${ showImpl('x) }
  def showImpl(x: Expr[Any])(using Quotes): Expr[String] = Expr(x.show)
";
    let defs = "package v
trait Validate[T, P]:
  type R
  final type Res = Result[R]
object Validate:
  type Aux[T, P, R0] = Validate[T, P] { type R = R0 }
  type Plain[T, P] = Aux[T, P, P]
class Result[A]
class Less[N]
class Not[P]
class Size[P]
object Less:
  given lessValidate[N](using ValueOf[N]): Validate.Plain[Int, Less[N]] = new Validate[Int, Less[N]] { type R = Less[N] }
object Not:
  given notValidate[T, P, R](using v: Validate.Aux[T, P, R]): Validate.Aux[T, Not[P], Not[v.Res]] =
    new Validate[T, Not[P]] { type R = Not[v.Res] }
object Size:
  given sizeValidate[P, RP](using v: Validate.Aux[Int, P, RP]): Validate.Aux[List[Int], Size[P], Size[RP]] =
    new Validate[List[Int], Size[P]] { type R = Size[RP] }
";
    let call = "lib.S.show(implicitly[v.Validate[List[Int], v.Size[v.Not[v.Less[3]]]]])";
    if let Some(out) = printed("macro-skolem-alias", &[("S.scala", lib), ("V.scala", defs)], call) {
        let dotty = "scala.Predef.implicitly[v.Validate[scala.List[scala.Int], v.Size[v.Not[v.Less[3]]]]](\
v.Size.sizeValidate[v.Not[v.Less[3]], v.Not[v.Result[v.Less[3]]]](v.Not.notValidate[scala.Int, v.Less[3], v.Less[3]](\
v.Less.lessValidate[3](new scala.ValueOf[3](3)))))\n";
        assert_eq!(out, dotty);
    }
}

/// A macro may make a local variable with `Flags.Deferred | Flags.Mutable` and define it without
/// a right-hand side, as tethys' reader derivation does (#1006).
#[test]
fn deferred_local_variables_made_by_macros() {
    let lib = "package lib
import scala.quoted.*
object D:
  inline def deferredVar: String = ${ deferredVarImpl }
  def deferredVarImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val flags = Flags.Deferred | Flags.Mutable
    val v = Symbol.newVal(Symbol.spliceOwner, \"v\", TypeRepr.of[Int], flags, Symbol.noSymbol)
    val read = Ref(v).asExprOf[Int]
    val shown = Expr(v.flags.show)
    val result = '{ $shown + \" \" + ($read + 1) }.asTerm
    Block(List(ValDef(v, None), Assign(Ref(v), '{ 41 }.asTerm)), result).asExprOf[String]
";
    if let Some(out) = printed("macro-deferred-var", &[("D.scala", lib)], "lib.D.deferredVar") {
        assert_eq!(out, "Flags.Deferred | Flags.Mutable 42\n");
    }
}

/// `TypeRepr.show` names a type parameter of a polymorphic constructor type by its name, a
/// member of a class `C` as `C#M` and the bounds of a higher-kinded type parameter as bounds
/// whose upper bound is a type lambda, which `TypeBounds.hi` gives, as dotty does (#1002, #1035,
/// #1036).
#[test]
fn show_of_param_refs_class_members_and_higher_kinded_bounds() {
    let lib = "package lib
import scala.quoted.*
class C:
  type Pair[X] = (X, X)
  class In
  def k(d: Pair[Int], i: In): Unit = ()
  def hk[F[_]](x: F[Int]): F[Int] = ???
object M:
  inline def param[T]: String = ${ paramImpl[T] }
  def paramImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[T].typeSymbol
    c.typeRef.memberType(c.primaryConstructor) match
      case PolyType(_, _, MethodType(_, List(p), _)) => Expr(p.show)
      case _ => Expr(\"other\")
  inline def members: String = ${ membersImpl }
  def membersImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[C]
    def mt(n: String) = c.memberType(c.typeSymbol.methodMember(n).head)
    val hi = mt(\"hk\") match
      case PolyType(_, List(b), _) => b.hi.show
    Expr(List(mt(\"k\").show, mt(\"hk\").show, hi).mkString(\"\\n\"))
";
    let defs = "case class L[A](value: A)\n";
    let call = "lib.M.param[L[Int]] + \"\\n\" + lib.M.members";
    if let Some(out) = printed_beside("macro-show-members", &[("P.scala", lib)], defs, call) {
        let dotty = "A
(d: lib.C#Pair[scala.Int], i: lib.C#In)scala.Unit
[F _ >: scala.Nothing <: [_$1 >: scala.Nothing <: scala.Any] =>> scala.Any](x: F[scala.Int])F[scala.Int]
[_$1 >: scala.Nothing <: scala.Any] =>> scala.Any
";
        assert_eq!(out, dotty);
    }
}

/// `Flags.show` of a class read from TASTy gives its flags with `NoInits` as dotty's
/// `TreeUnpickler` gives it, from the class body alone (#1010).
#[test]
fn flags_show_of_classes_from_tasty() {
    let lib = "package lib
import scala.quoted.*
abstract class A0(n: Int)
class B0 extends A0(1)
trait T1 { val x = 1 }
transparent trait Tr
object M:
  inline def flags[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    Expr(s.fullName + \" \" + s.flags.show)
";
    let call = "List(lib.M.flags[scala.util.Left[Int, Int]], lib.M.flags[None.type], lib.M.flags[lib.B0], \
                lib.M.flags[lib.T1], lib.M.flags[lib.Tr]).mkString(\"\\n\")";
    if let Some(out) = printed("macro-flags-classes", &[("F.scala", lib)], call) {
        let dotty = "scala.util.Left Flags.Case | Flags.Final | Flags.NoInits | Flags.Scala2x
scala.None$ Flags.Case | Flags.Final | Flags.Module | Flags.NoInits | Flags.Scala2x
lib.B0 Flags.NoInits
lib.T1 Flags.Trait
lib.Tr Flags.NoInits | Flags.Trait | Flags.Transparent
";
        assert_eq!(out, dotty);
    }
}

const DECLARATIONS: &str = "package lib
import scala.quoted.*
object M:
  inline def own[T]: String = ${ ownImpl[T] }
  def ownImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.declarations.filter(_.isTerm).map(_.fullName).mkString(\", \"))
  inline def companion[T]: String = ${ companionImpl[T] }
  def companionImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val decls = TypeRepr.of[T].typeSymbol.companionModule.declarations
    Expr(decls.map(d => s\"${d.fullName} ${d.flags.show}\").mkString(\", \"))
";

const STACKABLE: &str = "trait Stack:
  def push(x: Int): Int = x
trait Logging extends Stack:
  abstract override def push(x: Int): Int = super.push(x)
class K(var c: Int):
  private def this() = this(1)
";

/// `Symbol.declarations` of a constructor proxy object lists its `apply` methods, one for each
/// constructor, and of `Symbol.noSymbol` (the companion of a trait without one) nothing, as in
/// dotty (#1059).
#[test]
fn declarations_of_constructor_proxies_and_no_symbol() {
    let call = "lib.M.companion[K] + \"|\" + lib.M.companion[Logging]";
    if let Some(out) = printed_beside("macro-decls-proxy", &[("M.scala", DECLARATIONS)], STACKABLE, call) {
        let dotty = "K$.apply Flags.Inline | Flags.Method | Flags.Synthetic, \
                     K$.apply Flags.Inline | Flags.Method | Flags.Private | Flags.Synthetic|\n";
        assert_eq!(out, dotty);
    }
}

/// A constructor proxy `apply` of a class read from TASTy has the type of its constructor with
/// the class as result, and the proxy object of a protected class is protected, as in dotty
/// (#1059).
#[test]
fn constructor_proxies_of_tasty_classes() {
    let lib = "package lib
import scala.quoted.*
class G[T](val x: T):
  def this(a: T, b: Int) = this(a)
class Outer:
  protected class Pt(i: Int)
object N:
  inline def companion[T]: String = ${ companionImpl[T] }
  def companionImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[T].typeSymbol.companionModule
    val types = c.moduleClass.declarations.map(d => c.termRef.memberType(d).show)
    Expr((c.flags.show :: types).mkString(\"; \"))
";
    let defs = "class Outer2 extends lib.Outer { def pt: String = lib.N.companion[Pt] }\n";
    let call = "lib.N.companion[lib.G[Int]] + \"\\n\" + new Outer2().pt";
    if let Some(out) = printed_beside("macro-proxy-tasty", &[("N.scala", lib)], defs, call) {
        let dotty = "Flags.Final | Flags.Lazy | Flags.Module | Flags.StableRealizable | Flags.Synthetic; \
                     [T _ >: scala.Nothing <: scala.Any](x: T)lib.G[T]; \
                     [T _ >: scala.Nothing <: scala.Any](a: T, b: scala.Int)lib.G[T]
Flags.Final | Flags.Lazy | Flags.Module | Flags.Protected | Flags.StableRealizable | Flags.Synthetic; \
                     (i: scala.Int)Outer.this.Pt
";
        assert_eq!(out, dotty);
    }
}

/// `Symbol.declarations` of a trait of the run lists its super accessor after its other members,
/// as dotty's `PostTyper` enters it before macros expand (#1059).
#[test]
fn declarations_of_the_run_list_super_accessors_last() {
    let lib = [("M.scala", DECLARATIONS)];
    if let Some(out) = printed_beside("macro-decls-this-run", &lib, STACKABLE, "lib.M.own[Logging]") {
        assert_eq!(out, "Logging.<init>, Logging.push, Logging.Logging$$super$push\n");
    }
}

/// A parameter declared with a projection `C#A` to an alias `A` of class `C`, also a
/// parameterized one applied, has the alias's right-hand side as its type, as dotty's
/// `reduceProjection` gives it (#1062).
#[test]
fn projections_to_aliases_are_dealiased() {
    let lib = "package lib
import scala.quoted.*
object M:
  inline def probe[T]: String = ${ probeImpl[T] }
  def probeImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val d = TypeRepr.of[T]
    Expr(d.typeSymbol.declaredMethods.map(m => m.name + d.memberType(m).show).mkString(\"\\n\"))
";
    let defs = "class C:
  type Pair[X] = (X, X)
  type Same = Int
  type Id[X] = X
  class In
class D:
  def k(c: C#Pair[Int]): Unit = ()
  def s(c: C#Same): Unit = ()
  def l(c: List[C#Pair[Int]]): Unit = ()
  def i(c: C#Id[String]): Unit = ()
  def n(c: C#In): Unit = ()
";
    if let Some(out) = printed_beside("macro-alias-projections", &[("M.scala", lib)], defs, "lib.M.probe[D]")
    {
        let dotty = "k(c: scala.Tuple2[scala.Int, scala.Int])scala.Unit
s(c: scala.Int)scala.Unit
l(c: scala.collection.immutable.List[scala.Tuple2[scala.Int, scala.Int]])scala.Unit
i(c: scala.Predef.String)scala.Unit
n(c: C#In)scala.Unit
";
        assert_eq!(out, dotty);
    }
}

/// `Symbol.annotations` of a class, its companion object, members and parameters is the same
/// before and after a macro called `Symbol.tree` on them, from TASTy and of the run, and
/// `Symbol.typeMember` of a package still finds an object's class or not, as in dotty (#1101).
#[test]
fn annotations_are_kept_after_symbol_tree() {
    let lib = "package lib
import scala.quoted.*
class note(val name: String) extends scala.annotation.StaticAnnotation
object N:
  inline def touch[T]: String = ${ touchImpl[T] }
  inline def notes[T]: String = ${ notesImpl[T] }
  def all(using Quotes)(c: quotes.reflect.Symbol): List[quotes.reflect.Symbol] =
    val members = c.declarations.filter(d => List(\"m\", \"v\", \"w\", \"T\", \"in\").contains(d.name)).sortBy(_.name)
    val params = c.primaryConstructor.paramSymss.flatten ::: c.declaredMethod(\"m\").flatMap(_.paramSymss.flatten)
    c :: c.companionModule :: c.companionModule.moduleClass :: members ::: params
  def touchImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    all(TypeRepr.of[T].typeSymbol).foreach(_.tree)
    Expr(\"\")
  def notesImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def show(s: Symbol) = s.name + s.annotations.filter(_.tpe <:< TypeRepr.of[note]).map(_.show).mkString(\"[\", \", \", \"]\")
    Expr(all(TypeRepr.of[T].typeSymbol).map(show).mkString(\" \"))
";
    let data = "package lib
@note(\"class\") class Data(@note(\"a\") a: Int):
  @note(\"m\") def m(@note(\"x\") x: Int, y: Int): Int = x
  @note(\"v\") val v: Int = 1
  @note(\"w\") var w: Int = 1
  @note(\"T\") type T = Int
  @note(\"in\") inline def in(i: Int): Int = i
@note(\"object\") object Data
";
    let call = "List(lib.N.notes[lib.Data], lib.N.touch[lib.Data], lib.N.notes[lib.Data]).mkString(\"\\n\")";
    let notes = "Data[new lib.note(\"class\")] Data[new lib.note(\"object\")] Data$[new lib.note(\"object\")] \
                 T[new lib.note(\"T\")] in[new lib.note(\"in\")] m[new lib.note(\"m\")] v[new lib.note(\"v\")] \
                 w[new lib.note(\"w\")] a[new lib.note(\"a\")] x[new lib.note(\"x\")] y[]";
    let dotty = format!("{notes}\n\n{notes}\n");
    let files = [("N.scala", lib), ("Data.scala", data)];
    if let Some(out) = printed("macro-notes-tasty", &files, call) {
        assert_eq!(out, dotty);
    }
    if let Some(out) = printed_in_one_run("macro-notes-run", &files, call) {
        assert_eq!(out, Ok(dotty));
    }
}

/// `Symbol.declarations` of a trait an earlier run of the suspended files compiled lists its
/// super accessor after its other members, as dotty's `PostTyper` enters it (#1059).
#[test]
fn declarations_of_an_earlier_run_list_super_accessors_last() {
    let files = [("M.scala", DECLARATIONS), ("D.scala", STACKABLE)];
    if let Some(out) = printed_in_one_run("macro-decls-earlier-run", &files, "lib.M.own[Logging]") {
        assert_eq!(out, Ok("Logging.<init>, Logging.push, Logging.Logging$$super$push\n".to_owned()));
    }
}

/// A macro's `Try` around `Method.toString` of a method whose modifiers the VM does not know, or
/// around `Method.invoke` of a method that does so, does not catch the refusal: the expansion is
/// refused, where dotty gives `public native int java.lang.Object.hashCode()`.
#[test]
fn reflective_refusals_are_not_caught() {
    let lib = "package lib
import scala.quoted.*
import scala.util.Try
class Refused { def shown(): String = classOf[Object].getMethod(\"hashCode\").toString }
object R:
  inline def invoked: String = ${ invokedImpl }
  def invokedImpl(using Quotes): Expr[String] =
    Expr(Try(classOf[Refused].getMethod(\"shown\").invoke(new Refused)).fold(_ => \"caught\", String.valueOf))
  inline def shown: String = ${ shownImpl }
  def shownImpl(using Quotes): Expr[String] =
    Expr(Try(classOf[Object].getMethod(\"hashCode\").toString).getOrElse(\"caught\"))
";
    let calls = [("macro-invoke-refused", "lib.R.invoked"), ("macro-tostring-refused", "lib.R.shown")];
    for (name, call) in calls {
        if let Some(out) = printed_in_one_run(name, &[("R.scala", lib)], call) {
            let err = out.expect_err("a refused expansion");
            assert!(err.contains("the VM cannot run: Method.toString of java.lang.Object.hashCode"), "{err}");
        }
    }
}

/// `declaredTypes` of an opaque type are those of its right-hand side's class, as its `typeRef`
/// goes through the `this` of its owner; `termRef` refers to any type (#1103).
#[test]
fn opaque_types_and_aliases_answer_as_dotty() {
    let lib = "package op\nimport scala.quoted.*\nobject Ids:\n  opaque type Pair[A] = (A, A)\n  \
               type Plain[A] = Map[A, Int]\n  type Abs[A] <: Set[A]\nobject M:\n  \
               inline def info: String = ${ impl }\n  def impl(using Quotes): Expr[String] =\n    \
               import quotes.reflect.*\n    \
               val ids = Symbol.requiredModule(\"op.Ids\").moduleClass\n    \
               val types = List(\"Pair\", \"Plain\", \"Abs\").map(ids.typeMember)\n    \
               val declared = types.map(t => (t :: t.declaredTypes).map(_.name).mkString(\" \"))\n    \
               val opaques = types.map(_.typeRef).collect { case t: TypeRef => t.isOpaqueAlias }\n    \
               val refs = types.map(_.termRef).map(t => s\"${t.termSymbol.name} ${t.name} ${t.show}\")\n    \
               Expr((declared ++ opaques ++ refs).mkString(\",\"))\n";
    let expected = "Pair T1 T2,Plain K V,Abs A,true,false,false,\
                    Pair Pair op.Ids.Pair,Plain Plain op.Ids.Plain,Abs Abs op.Ids.Abs\n";
    if let Some(out) = printed("opaquemembers", &[("M.scala", lib)], "op.M.info") {
        assert_eq!(out, expected);
    }
}

/// Macro reflection on a quote answers as dotty: `show` and `Symbol.annotations` of its
/// definitions keep their annotations, `Symbol.spliceOwner` in a nested splice is the definition
/// of the quote around it (else the outer `Quotes`' owner, or the symbol of `asQuotes`), and
/// `asTerm` of the same `Expr` and the parts of the same tree are equal (#926).
#[test]
fn quotes_keep_annotations_owners_and_tree_identity() {
    let lib = "package pt
import scala.quoted.*
class note(val s: String) extends scala.annotation.StaticAnnotation
object M:
  inline def shown: String = ${ shownImpl }
  def shownImpl(using Quotes): Expr[String] = Expr('{ @note(\"a\") def f(n: Int): Int = n + 1; f(2) }.show)
  inline def owner: String = ${ ownerImpl }
  def ownerImpl(using Quotes): Expr[String] =
    '{ val f = (n: Int) => ${ inner('n) }; val g = ${ named }; ${ named } + f(1) + g }
  def inner(n: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    '{ ${ Expr(Symbol.spliceOwner.name) } + $n }
  def named(using Quotes): Expr[String] =
    import quotes.reflect.*
    val w = Symbol.newVal(Symbol.spliceOwner, \"w\", TypeRepr.of[Int], Flags.EmptyFlags, Symbol.noSymbol)
    val q2 = w.asQuotes
    Expr(Symbol.spliceOwner.name + \" \" + (q2.reflect.Symbol.spliceOwner == w) + \" \")
  inline def same: String = ${ sameImpl }
  def sameImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = '{ def f(n: Int): Int = n + 1; f(2) }
    def body(t: Term) = t match
      case Inlined(_, _, b) => b
      case b => b
    val parts = List(q.asTerm == q.asTerm, body(q.asTerm) == body(q.asTerm), q.asTerm.asExpr == q, q == q.asTerm)
    Expr(parts.mkString(\" \"))
  inline def anns: String = ${ annsImpl }
  def annsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    '{ @deprecated(\"d\", \"1\") val z = 3; z }.asTerm match
      case Inlined(_, _, Block(List(d: ValDef), _)) => Expr(d.symbol.annotations.map(_.tpe.show).toString)
      case Block(List(d: ValDef), _) => Expr(d.symbol.annotations.map(_.tpe.show).toString)
      case t => Expr(\"?\")
";
    let call = "List(pt.M.shown, pt.M.owner, pt.M.same, pt.M.anns).mkString(\"\\n\")";
    let dotty = "{\n  @pt.note(\"a\") def f(n: scala.Int): scala.Int = n.+(1)\n  f(2)\n}\n\
                 macro true $anonfun1g true \ntrue true true false\nList(scala.deprecated)\n";
    let files = [("M.scala", lib)];
    if let Some(out) = printed("quote-reflection-tasty", &files, call) {
        assert_eq!(out, dotty);
    }
    if let Some(out) = printed_in_one_run("quote-reflection-run", &files, call) {
        assert_eq!(out, Ok(dotty.to_owned()));
    }
}

/// Annotations of a quote's definitions that name a later definition (also a sealed trait's
/// `@Child`s) or hold a splice are read as dotty reads them; `Symbol.spliceOwner` in a class's
/// parents is its constructor, in its body's statements its local dummy; an `Expr` of an outer
/// splice scope differs from the same tree's `asExpr` in a nested splice (#926).
#[test]
fn quotes_read_annotations_lazily_and_answer_class_owners_and_scopes() {
    let lib = r#"package pq
import scala.quoted.*
class note(val s: String) extends scala.annotation.StaticAnnotation
class Base(val s: String):
  def get: String = s
object M:
  def anns(using Quotes)(t: quotes.reflect.Tree): String =
    import quotes.reflect.*
    val acc = new TreeAccumulator[List[String]]:
      def foldTree(xs: List[String], tree: Tree)(owner: Symbol): List[String] = tree match
        case d: Definition if d.symbol.annotations.nonEmpty =>
          foldOverTree(xs :+ (d.symbol.name + ":" + d.symbol.annotations.map(_.show).mkString(",")), tree)(owner)
        case _ => foldOverTree(xs, tree)(owner)
    acc.foldTree(Nil, t)(Symbol.spliceOwner).mkString(";")
  inline def later: String = ${ laterImpl }
  def laterImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(anns('{ @note(l) def f(n: Int): Int = n + 1; def l: String = "x"; f(2) }.asTerm))
  inline def kids: String = ${ kidsImpl }
  def kidsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = '{ sealed trait T; class A(val i: Int) extends T; object B extends T; (new A(1): T) match { case a: A => a.i; case B => 0 } }
    Expr(anns(q.asTerm))
  inline def kidsRun: Int = ${ '{ sealed trait T; class A(val i: Int) extends T; object B extends T; (new A(1): T) match { case a: A => a.i; case B => 0 } } }
  inline def hole(inline s: String): String = ${ holeImpl('s) }
  def holeImpl(s: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = '{ @note(${ Expr("h") }) def f(n: Int): Int = n + 1; @note($s) def g(m: Int): Int = m; f(g(2)) }
    Expr(q.show + " | " + anns(q.asTerm))
  def own(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(Symbol.spliceOwner.name + "/" + Symbol.spliceOwner.owner.name)
  inline def owners: String = ${ ownersImpl }
  def ownersImpl(using Quotes): Expr[String] =
    '{ class C { var r = ""; r = ${ own } }; new Base(${ own }) {}.get + " " + new C().r }
  inline def scope(inline x: Int): String = ${ scopeImpl('x) }
  def cmp(x: Expr[Int], q: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(List(x.asTerm.asExpr == x, q.asTerm.asExpr == q, x.asTerm == x.asTerm).mkString(","))
  def scopeImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val q = '{ 1 + 2 }
    val outer = List(x.asTerm.asExpr == x, q.asTerm.asExpr == q).mkString(",")
    '{ ${ Expr(outer) } + " / " + ${ cmp(x, q) } }
"#;
    let defs = "object K { val k = 4 }\n";
    let call = r#"List(pq.M.later, pq.M.kids, pq.M.kidsRun, pq.M.hole("o" + K.k), pq.M.owners, pq.M.scope(K.k + 1)).mkString("\n")"#;
    let dotty = r#"f:new pq.note(l)
T:new scala.annotation.internal.Child[B.type](),new scala.annotation.internal.Child[A]()
1
{
  @pq.note("h") def f(n: scala.Int): scala.Int = n.+(1)
  @pq.note("o".+(K.k)) def g(m: scala.Int): scala.Int = m
  f(g(2))
} | f:new pq.note("h");g:new pq.note("o".+(K.k))
<init>/$anon <local C>/C
true,true / false,false,true
"#;
    if let Some(out) = printed_beside("quote-lazy-annotations-tasty", &[("M.scala", lib)], defs, call) {
        assert_eq!(out, dotty);
    }
    let files = [("M.scala", lib), ("K.scala", defs)];
    if let Some(out) = printed_in_one_run("quote-lazy-annotations-run", &files, call) {
        assert_eq!(out, Ok(dotty.to_owned()));
    }
}

/// Splices in the annotations of a quote's definitions run in dotty's order (a definition's
/// annotations before its children), also in a quote with a spliced type; `asExpr` makes an
/// `Expr` of the splice scope of the `Quotes` whose `reflect` it uses (#926).
#[test]
fn quote_annotation_splices_run_in_order_and_exprs_keep_their_scope() {
    let lib = r#"package po
import scala.quoted.*
class note(val i: String) extends scala.annotation.StaticAnnotation
object M:
  inline def order: String = ${ orderImpl }
  def orderImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    var n = 0
    def next(): Expr[String] = { n += 1; Expr(n.toString) }
    val q = '{
      val a = ${ next() }
      @note(${ next() }) def f(@note(${ next() }) p: String): String = p + ${ next() }
      val b = ${ next() }
      s"a=$a f=${f("")} b=$b"
    }
    val anns = q.asTerm match
      case Inlined(_, _, Block(stats, _)) =>
        stats.collect { case d: DefDef => d.symbol.annotations.map(_.show).mkString(",") + " param " + d.termParamss.head.params.head.symbol.annotations.map(_.show).mkString(",") }.mkString
      case t => "shape"
    '{ $q + " | " + ${ Expr(anns) } }
  inline def styp[T](x: T): String = ${ stypImpl[T]('x) }
  def stypImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] =
    import quotes.reflect.*
    var n = 0
    def next(): Expr[String] = { n += 1; Expr("s" + n) }
    val q = '{
      @note(${ next() }) def f(p: T): T = p
      val b = ${ next() }
      f($x).toString + b
    }
    val anns = q.asTerm match
      case Inlined(_, _, Block(stats, _)) => stats.collect { case d: DefDef => d.symbol.annotations.map(_.show).mkString(",") }.mkString
      case t => "shape"
    '{ $q + " | " + ${ Expr(anns) } }
  inline def sc(inline x: Int): String = ${ scImpl('x) }
  def scImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val seen = scala.collection.mutable.Set[Expr[Any]](x)
    val t = x.asTerm
    val top = (t.asExpr == x).toString
    '{ ${ Expr(top) } + " / " + ${ val a = t.asExpr; Expr(List(a == x, seen.contains(a), x.asTerm.asExpr == x).mkString(",")) } }
  def inner(using Quotes): Expr[String] = '{ @note("i") def k: String = "v"; k }
  inline def nest: String = ${ nestImpl }
  def nestImpl(using Quotes): Expr[String] =
    val q = '{ @note(${ inner }) def f: String = "f"; f }
    Expr(q.show)
"#;
    let defs = "object K { val k = 4 }\n";
    let call = r#"List(po.M.order, po.M.styp(42), po.M.sc(K.k + 1), po.M.nest).mkString("\n")"#;
    let nest = "{\n  @po.note({\n    @po.note(\"i\") def k: java.lang.String = \"v\"\n\n    (k: java.lang.String)\n  }) def f: java.lang.String = \"f\"\n\n  (f: java.lang.String)\n}\n";
    let dotty = format!(
        "a=1 f=4 b=5 | new po.note(\"2\") param new po.note(\"3\")\n42s2 | new po.note(\"s1\")\ntrue / true,true,true\n{nest}"
    );
    if let Some(out) = printed_beside("quote-annotation-order-tasty", &[("M.scala", lib)], defs, call) {
        assert_eq!(out, dotty);
    }
    let files = [("M.scala", lib), ("K.scala", defs)];
    if let Some(out) = printed_in_one_run("quote-annotation-order-run", &files, call) {
        assert_eq!(out, Ok(dotty));
    }
}

/// Classes and members defined in a quote or an inline method of a library keep their
/// annotations in the class file, also the members of a class local to an inline method, Java
/// annotations in dotty's order: `@SerialVersionUID`, Java annotations, `@throws` and
/// `@volatile`, as in dotty (#1265).
#[test]
fn classes_in_quotes_and_inline_methods_keep_their_annotations() {
    let lib = r#"package qa
import scala.quoted.*
object M:
  inline def uid: Long = ${ uidImpl }
  def uidImpl(using Quotes): Expr[Long] =
    '{ @SerialVersionUID(7L) class S extends Serializable; java.io.ObjectStreamClass.lookup(classOf[S]).getSerialVersionUID }
  inline def made: AnyRef = ${ madeImpl }
  def madeImpl(using Quotes): Expr[AnyRef] = '{
    @java.lang.FunctionalInterface @java.lang.Deprecated @deprecated("c", "1") class S:
      @throws[java.io.IOException] def t(): Int = 1
      @java.lang.Deprecated val f: Int = 2
    new S
  }
  inline def inlined: AnyRef =
    @SerialVersionUID(8L) @java.lang.FunctionalInterface @java.lang.Deprecated class I extends Serializable
    new I
  inline def members: AnyRef =
    class K:
      @throws[java.io.IOException] def t(): Int = 1
      @java.lang.Deprecated val f: Int = 2
      @volatile var v: Int = 3
    new K
"#;
    let defs = r#"def anns(a: Array[java.lang.annotation.Annotation]) = a.map(_.annotationType.getName).mkString(",")
def shown(c: Class[?]): String =
  val t = c.getDeclaredMethod("t").getExceptionTypes.map(_.getName).mkString(",")
  List(anns(c.getAnnotations), t, anns(c.getDeclaredField("f").getAnnotations)).mkString(" ")
def uid(c: Class[?]): String = java.io.ObjectStreamClass.lookup(c).getSerialVersionUID.toString
def volatile(c: Class[?]): Boolean = java.lang.reflect.Modifier.isVolatile(c.getDeclaredField("v").getModifiers)
"#;
    let call = r#"s"${qa.M.uid} ${shown(qa.M.made.getClass)} ${uid(qa.M.inlined.getClass)} ${anns(qa.M.inlined.getClass.getAnnotations)} ${shown(qa.M.members.getClass)} ${volatile(qa.M.members.getClass)}""#;
    if let Some(out) = printed_beside("quoted-class-annotations", &[("M.scala", lib)], defs, call) {
        let dotty = "7 java.lang.Deprecated,java.lang.FunctionalInterface java.io.IOException \
                     java.lang.Deprecated 8 java.lang.Deprecated,java.lang.FunctionalInterface  \
                     java.io.IOException java.lang.Deprecated true\n";
        assert_eq!(out, dotty);
    }
}

/// `Symbol.flags` of Java classes of the JDK and of a source of the run, their objects, members and
/// parameters, of class type parameters read from TASTy and of `Any` are dotty's, but for the object
/// dotty gives an interface without static members and the `Abstract` it gives an enum (#871).
#[test]
fn java_symbols_have_dotty_s_flags() {
    let lib = r#"package jf
import scala.quoted.*
class Box[A]
object M {
  inline def of[T](inline members: String): String = ${ ofImpl[T]('members) }
  def ofImpl[T: Type](members: Expr[String])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val all = List("Abstract" -> Flags.Abstract, "AbsOverride" -> Flags.AbsOverride, "Deferred" -> Flags.Deferred,
      "Enum" -> Flags.Enum, "Final" -> Flags.Final, "JavaDefined" -> Flags.JavaDefined, "JavaStatic" -> Flags.JavaStatic,
      "JavaAnnotation" -> Flags.JavaAnnotation, "Lazy" -> Flags.Lazy, "Method" -> Flags.Method, "Module" -> Flags.Module,
      "Mutable" -> Flags.Mutable, "Open" -> Flags.Open, "Param" -> Flags.Param, "Private" -> Flags.Private,
      "Protected" -> Flags.Protected, "Sealed" -> Flags.Sealed, "Synthetic" -> Flags.Synthetic, "Trait" -> Flags.Trait,
      "Transparent" -> Flags.Transparent)
    def shown(s: Symbol): String =
      if (s.isNoSymbol) "none" else s.name + "[" + all.collect { case (n, f) if s.flags.is(f) => n }.mkString(" ") + "]"
    val c = TypeRepr.of[T].typeSymbol
    val o = c.companionModule
    val owners = c :: (if (o.isNoSymbol) Nil else List(o.moduleClass))
    val found = members.valueOrAbort.split(' ').toList.filter(_.nonEmpty).flatMap { n =>
      owners.flatMap(k => k.declarations.filter(_.name == n).take(1))
    }
    val params = found.flatMap(_.paramSymss.flatten.take(1)).map(p => shown(p).dropWhile(_ != '['))
    Expr(((List(c, o) ++ owners.drop(1) ++ found).map(shown) ++ params).mkString(" "))
  }
}
"#;
    let java = r"package js;
public class J<T> {
  protected J(int size) {}
  public static final int LIMIT = 3;
  public int open;
  public static native void nat(long l);
  public enum Kind { ONE, TWO }
  public interface Shape { void draw(int at); default void hide() {} }
  public @interface Mark { int value(); }
}
";
    let call = r#"List(
  jf.M.of[java.util.ArrayList[Int]]("E size add"),
  jf.M.of[java.lang.Runnable]("run").replaceAll("Runnable\\$?\\[Final[^\\]]*\\] |none ", ""),
  jf.M.of[java.util.Map[Int, Int]]("getOrDefault"),
  jf.M.of[java.util.Map.Entry[Int, Int]](""),
  jf.M.of[java.lang.Integer]("MAX_VALUE parseInt"),
  jf.M.of[java.util.concurrent.TimeUnit]("SECONDS").replace(" Sealed", "").replace("Abstract ", ""),
  jf.M.of[js.J[Int]]("T LIMIT open nat"),
  jf.M.of[js.J.Kind]("ONE"),
  jf.M.of[js.J.Shape]("draw hide"),
  jf.M.of[js.J.Mark]("value"),
  jf.M.of[jf.Box[Int]]("A"),
  jf.M.of[Any](""),
  jf.M.of[Here[Int]]("X")
).mkString("\n")"#;
    if let Some(out) =
        printed_with("java-symbol-flags", (&[("M.scala", lib)], &[("J.java", java)]), "class Here[X]\n", call)
    {
        assert_eq!(
            out,
            r"ArrayList[JavaDefined] ArrayList[Final JavaDefined Lazy Module] ArrayList$[Final JavaDefined Module] E[Deferred Param Private] size[JavaDefined Method] add[JavaDefined Method] [Param Synthetic]
Runnable[Abstract JavaDefined Trait] run[Deferred JavaDefined Method]
Map[Abstract JavaDefined Trait] Map[Final JavaDefined Lazy Module] Map$[Final JavaDefined Module] getOrDefault[JavaDefined Method] [Param Synthetic]
Entry[Abstract JavaDefined JavaStatic Trait] Entry[AbsOverride Final JavaDefined JavaStatic Lazy Module] Entry$[Final JavaDefined JavaStatic Module]
Integer[Final JavaDefined] Integer[Final JavaDefined Lazy Module] Integer$[Final JavaDefined Module] MAX_VALUE[Final JavaDefined JavaStatic] parseInt[JavaDefined JavaStatic Method] [Param Synthetic]
TimeUnit[Enum Final JavaDefined] TimeUnit[Final JavaDefined Lazy Module] TimeUnit$[Final JavaDefined Module] SECONDS[Enum Final JavaDefined JavaStatic]
J[JavaDefined] J[Final JavaDefined Lazy Module] J$[Final JavaDefined Module] T[JavaDefined Param Private] LIMIT[Final JavaDefined JavaStatic] open[JavaDefined Mutable] nat[Deferred JavaDefined JavaStatic Method] [JavaDefined Mutable Param]
Kind[Abstract Enum JavaDefined JavaStatic Sealed] Kind[Final JavaDefined JavaStatic Lazy Module] Kind$[Enum Final JavaDefined JavaStatic Module] ONE[Enum JavaDefined JavaStatic]
Shape[JavaDefined JavaStatic Trait] Shape[Final JavaDefined JavaStatic Lazy Module] Shape$[Final JavaDefined JavaStatic Module] draw[Deferred JavaDefined Method] hide[JavaDefined Method] [JavaDefined Mutable Param]
Mark[JavaDefined JavaStatic JavaAnnotation Trait] Mark[Final JavaDefined JavaStatic Lazy Module] Mark$[Final JavaDefined JavaStatic Module] value[Deferred JavaDefined Method]
Box[] Box[Final Lazy Module Synthetic] Box$[Final Module Synthetic] A[Deferred Param Private]
Any[Abstract Open Transparent] none
Here[] Here[Final Lazy Module Synthetic] Here$[Final Module Synthetic] X[Param Private]
"
        );
    }
}

/// A quote selects members of a spliced expression whose type is an inner class of an unstable prefix,
/// `Enumeration#Value`, `Outer#Inner` or `Gen[Int]#In[String]` (#1376).
#[test]
fn quotes_select_members_of_inner_class_expressions() {
    let lib = r"package iq
import scala.quoted.*
class Outer { class Inner(val v: Int) { def w(k: Int): Int = v + k; def self: Inner = this } }
class Gen[A] { class In[B](val a: A, val b: B); trait Tr { def t: Int = 4 } }
object M {
  inline def id[T](inline x: T): String = ${ idImpl[T]('x) }
  def idImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    val e = x.asInstanceOf[Expr[Enumeration#Value]]
    '{ $e.id.toString + $e.toString }
  }
  inline def inner[T](inline x: T): Int = ${ innerImpl[T]('x) }
  def innerImpl[T: Type](x: Expr[T])(using Quotes): Expr[Int] = {
    val e = x.asInstanceOf[Expr[Outer#Inner]]
    '{ $e.v + $e.w(2) + $e.self.v }
  }
  inline def gen[T, U](inline x: T, inline y: U): String = ${ genImpl[T, U]('x, 'y) }
  def genImpl[T: Type, U: Type](x: Expr[T], y: Expr[U])(using Quotes): Expr[String] = {
    val (i, t) = (x.asInstanceOf[Expr[Gen[Int]#In[String]]], y.asInstanceOf[Expr[Gen[Int]#Tr]])
    '{ ($i.a + 1).toString + $i.b.length + $t.t }
  }
}
";
    let defs = r"object Color extends Enumeration { val Red, Green = Value }
val outer = new iq.Outer
val gen = new iq.Gen[Int]
";
    let call = r#"List(iq.M.id[Color.Value](Color.Green), iq.M.inner(new outer.Inner(3)), iq.M.gen(new gen.In(1, "abc"), new gen.Tr {})).mkString(" ")"#;
    if let Some(out) = printed_beside("inner-class-members", &[("M.scala", lib)], defs, call) {
        assert_eq!(
            out,
            r"1Green 11 234
"
        );
    }
}

/// `Return.apply` returns from a method the macro made, also out of a function in it (#1378).
#[test]
fn a_macro_returns_from_the_method_it_makes() {
    let lib = r#"package rt
import scala.quoted.*
object M {
  inline def run(inline n: Int): Int = ${ impl('n, false) }
  inline def nonLocal(inline n: Int): Int = ${ impl('n, true) }
  def impl(n: Expr[Int], inLambda: Boolean)(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val m = Symbol.newMethod(Symbol.spliceOwner, "m", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int]))
    val made = Return('{ 1 }.asTerm, m)
    val Return(Literal(IntConstant(1)), from) = made: @unchecked
    assert(from == m && made.tpe =:= TypeRepr.of[Nothing])
    val early = made.asExprOf[Unit]
    val body =
      if (inLambda) '{ List(1).foreach(_ => if ($n > 3) $early); 2 }
      else '{ if ($n > 3) $early; 2 }
    val d = DefDef(m, _ => Some(body.asTerm.changeOwner(m)))
    Block(List(d), Apply(Ref(m), Nil)).asExprOf[Int]
  }
}
"#;
    let defs = "";
    let call = "List(rt.M.run(4), rt.M.run(3), rt.M.nonLocal(4), rt.M.nonLocal(3))";
    if let Some(out) = printed_beside("macro-return", &[("M.scala", lib)], defs, call) {
        assert_eq!(
            out,
            r"List(1, 2, 1, 2)
"
        );
    }
}

/// `ImplicitSearchFailure.explanation` names both candidates of an ambiguity and the type nothing was
/// found for (#1377).
#[test]
fn implicit_search_failures_are_explained() {
    let lib = r#"package wy
import scala.quoted.*
class Codec[A]
class Shape
object Shape { given s1: Codec[Shape] = new Codec[Shape]; given s2: Codec[Shape] = new Codec[Shape] }
object M {
  inline def find[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    Expr(Implicits.search(TypeRepr.of[Codec[T]]) match {
      case s: ImplicitSearchSuccess => "found"
      case f: AmbiguousImplicits => "ambiguous: " + f.explanation
      case f: ImplicitSearchFailure => f.explanation
    })
  }
}
"#;
    let defs = r"import wy.*
def local = {
  given codec1: Codec[Int] = new Codec[Int]
  given codec2: Codec[Int] = new Codec[Int]
  M.find[Int]
}
def param(using c: Codec[Byte], d: Codec[Byte]) = M.find[Byte]
";
    let call =
        r#"List(local, param(using new Codec, new Codec), M.find[Shape], M.find[String]).mkString("\n")"#;
    if let Some(out) = printed_beside("search-explanation", &[("M.scala", lib)], defs, call) {
        assert_eq!(
            out,
            r"ambiguous: both given instance codec2 and given instance codec1 match type wy.Codec[Int]
ambiguous: both parameter d and parameter c match type wy.Codec[Byte]
ambiguous: both given instance s1 in object Shape and given instance s2 in object Shape match type wy.Codec[wy.Shape]
no implicit values were found that match type wy.Codec[String]
"
        );
    }
}

/// `Ref.term(TermRef(prefix, name))` of an inherited object keeps the prefix: `Nested.User`, `In.this.User`
/// (#1376).
#[test]
fn references_to_inherited_objects_keep_their_prefix() {
    let lib = r#"package pr
import scala.quoted.*

object M {
  inline def default[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val tpe = TypeRepr.of[T]
    val m = tpe.typeSymbol.companionModule
    val ref = (tpe match { case AppliedType(t, _) => t; case t => t }) match {
      case TypeRef(pre, _) => Ref.term(TermRef(pre, m.name))
    }
    val method = m.moduleClass.declaredMethod("$lessinit$greater$default$2").head
    val sel = Select(ref, method)
    val made = (method.paramSymss match {
      case Nil => sel
      case _ => TypeApply(sel, tpe.typeArgs.map(Inferred(_)))
    }).asExprOf[Int]
    '{ ${ Expr(ref.show(using Printer.TreeStructure)) } + " " + $made }
  }
}
"#;
    let defs = r#"trait Nested {
  case class User(name: String, age: Int = 42)
  case class Box[A](a: A, n: Int = 43)
}
object Nested extends Nested { val d = pr.M.default[User]; val b = pr.M.default[Box[String]] }
class In extends Nested { val d = pr.M.default[User] }
"#;
    let call = r#"List(Nested.d, Nested.b, new In().d, pr.M.default[Nested.User]).mkString("\n")"#;
    if let Some(out) = printed_beside("inherited-object-ref", &[("M.scala", lib)], defs, call) {
        assert_eq!(
            out,
            r#"Ident("User") 42
Ident("Box") 43
Select(This(Some("In")), "User") 42
Ident("User") 42
"#
        );
    }
}

/// A definition a macro makes with a right-hand side of another type is an error, as dotty's
/// retyping of the expansion finds: `val x: String = 1` (found by jsoniter-scala's tests).
#[test]
fn definitions_a_macro_makes_have_right_hand_sides_of_their_type() {
    let lib = r#"package il
import scala.quoted.*

object M {
  inline def first[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val tpe = TypeRepr.of[T]
    val m = tpe.typeSymbol.companionModule
    val method = m.moduleClass.declaredMethod("$lessinit$greater$default$1").head
    val default = TypeApply(Select(Ref(m), method), tpe.typeArgs.map(Inferred(_)))
    val sym = Symbol.newVal(Symbol.spliceOwner, "x", tpe.typeArgs.head, Flags.EmptyFlags, Symbol.noSymbol)
    val v = ValDef(sym, Some(default))
    Block(List(v), '{ "made" }.asTerm).asExprOf[String]
  }
}
"#;
    let defs = "case class Poly[A, B](i: A = 1, cs: List[B] = Nil)\n";
    let call = r#"List(il.M.first[Poly[Int, String]], il.M.first[Poly[Any, String]]).mkString(" ") + "\n"
      + scala.compiletime.testing.typeCheckErrors("il.M.first[Poly[String, Int]]").map(_.message).mkString"#;
    if let Some(out) = printed_beside("ill-typed-definition", &[("M.scala", lib)], defs, call) {
        assert_eq!(out, "made made\nFound:    Int\nRequired: String\n");
    }
}

/// A value a macro gives for `Unit`, as `val x: Unit = 1`, `x = 1` or an argument, is discarded, as in
/// dotty's retyping of the expansion; it threw a `ClassCastException`. A condition that is no
/// `Boolean` is an error.
#[test]
fn values_a_macro_gives_for_unit_are_discarded() {
    let lib = r#"package ud
import scala.quoted.*

object M {
  def take(u: Unit): String = "took " + u
  inline def made(inline k: Int): String = ${ impl('k) }
  def impl(k: Expr[Int])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val (n, one) = ('{ List(1).size }.asTerm, '{ 1 }.asTerm)
    val unit = TypeRepr.of[Unit]
    val x = Symbol.newVal(Symbol.spliceOwner, "x", unit, Flags.Mutable, Symbol.noSymbol)
    def shown(t: Term) = '{ String.valueOf(${ t.asExpr }) }.asTerm
    val made = k.valueOrAbort match {
      case 1 => Block(List(ValDef(x, Some(n))), shown(Ref(x)))
      case 2 => Block(List(ValDef(x, Some('{ () }.asTerm)), Assign(Ref(x), n)), shown(Ref(x)))
      case 3 => Select.overloaded('{ M }.asTerm, "take", Nil, List(n))
      case 4 => shown(If(one, n, n))
      case 5 => shown(Match(n, List(CaseDef(Wildcard(), Some(one), n), CaseDef(Wildcard(), None, n))))
    }
    made.asExprOf[String]
  }
}
"#;
    let call = r#"List(ud.M.made(1), ud.M.made(2), ud.M.made(3)).mkString(" ") + "\n"
      + List(scala.compiletime.testing.typeCheckErrors("ud.M.made(4)"),
          scala.compiletime.testing.typeCheckErrors("ud.M.made(5)")).map(_.map(_.message)).mkString("\n")"#;
    if let Some(out) = printed_beside("discarded-for-unit", &[("M.scala", lib)], "", call) {
        let error = "List(Found:    (1 : Int)\nRequired: Boolean)\n";
        assert_eq!(out, format!("() () took ()\n{}", error.repeat(2)));
    }
}

/// Methods a macro makes whose result and parameter types name parameters of theirs, value ones and
/// type ones, of the same or an earlier clause, also nested and with a `ValDef` of such a type
/// inside, are compiled; `(a : Int)` was refused for the result type `a.type`.
#[test]
fn methods_a_macro_makes_have_types_naming_their_parameters() {
    let lib = r#"package dm
import scala.quoted.*

class O(val i: Int) { type I = Int; class In(val s: String); val in = new In("in" + i) }

object M {
  inline def made(inline k: Int): Any = ${ impl('k) }
  def impl(k: Expr[Int])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    val (int, list) = (TypeRepr.of[Int], TypeRepr.of[List])
    val (one, two) = (Literal(IntConstant(1)), Literal(IntConstant(2)))
    def meth(tpe: TypeRepr) = Symbol.newMethod(Symbol.spliceOwner, "m", tpe)
    def bounds(n: Int) = List.fill(n)(TypeBounds.empty)
    def listOf(t: TypeRepr, e: Term): Term = t.asType match {
      case '[t] => '{ List[t](${ e.asExprOf[t] }) }.asTerm
    }
    def value(m: Symbol, t: TypeRepr, rhs: Term): Term = {
      val v = Symbol.newVal(m, "v", t, Flags.EmptyFlags, Symbol.noSymbol)
      Block(List(ValDef(v, Some(rhs))), Ref(v))
    }
    def tpe(t: Tree): TypeRepr = t match {
      case t: TypeTree => t.tpe
      case t: Term => t.tpe
    }
    def call(m: Symbol, targs: List[TypeRepr], args: List[Term]*): Term = {
      val f = if (targs.isEmpty) Ref(m) else Ref(m).appliedToTypes(targs)
      f.appliedToArgss(args.toList)
    }
    val (m, rhs, use) = k.valueOrAbort match {
      case 1 =>
        val m = meth(MethodType(List("a"))(_ => List(int),
          a => MethodType(List("b"))(_ => List(a.param(0)), _ => a.param(0))))
        (m, (ps: List[List[Tree]]) => ps(1)(0).asInstanceOf[Term], call(m, Nil, List(one), List(one)))
      case 2 =>
        val m = meth(MethodType(List("a"))(_ => List(int),
          a => MethodType(List("b"))(_ => List(int), _ => list.appliedTo(a.param(0)))))
        (m, (ps: List[List[Tree]]) => listOf(tpe(ps(0)(0)), ps(0)(0).asInstanceOf[Term]),
          call(m, Nil, List(one), List(two)))
      case 3 =>
        val m = meth(PolyType(List("T"))(_ => bounds(1),
          t => MethodType(List("x"))(_ => List(t.param(0)),
            _ => MethodType(List("y"))(_ => List(list.appliedTo(t.param(0))), _ => t.param(0)))))
        (m, (ps: List[List[Tree]]) => value(m, tpe(ps(0)(0)), ps(1)(0).asInstanceOf[Term]),
          call(m, List(int), List(one), List('{ List(2) }.asTerm)))
      case 4 =>
        val m = meth(PolyType(List("T", "U"))(_ => bounds(2),
          t => MethodType(List("x", "y"))(_ => List(t.param(0), t.param(1)),
            _ => list.appliedTo(list.appliedTo(t.param(1))))))
        (m, (ps: List[List[Tree]]) => {
          val u = tpe(ps(0)(1))
          value(m, list.appliedTo(list.appliedTo(u)), listOf(list.appliedTo(u), listOf(u, ps(1)(1).asInstanceOf[Term])))
        }, call(m, List(int, int), List(one, two)))
      case 5 =>
        val in = TypeRepr.of[O].typeSymbol.typeMember("In")
        val m = meth(MethodType(List("o"))(_ => List(TypeRepr.of[O]), o => o.param(0).select(in)))
        (m, (ps: List[List[Tree]]) => {
          val o = ps(0)(0).asInstanceOf[Term]
          value(m, o.tpe.select(in), Select.unique(o, "in"))
        }, Select.unique(call(m, Nil, List('{ new O(5) }.asTerm)), "s"))
      case 6 =>
        val m = meth(MethodType(List("a"))(_ => List(int), a => a.param(0)))
        (m, (ps: List[List[Tree]]) => {
          val a = ps(0)(0).asInstanceOf[Term]
          value(m, a.tpe, a)
        }, call(m, Nil, List(one)))
    }
    Block(List(DefDef(m, ps => Some(rhs(ps).changeOwner(m)))), use).asExpr
  }
}
"#;
    let call = r#"List(dm.M.made(1), dm.M.made(2), dm.M.made(3), dm.M.made(4), dm.M.made(5), dm.M.made(6)).mkString(" ")"#;
    if let Some(out) = printed("dependent-made", &[("M.scala", lib)], call) {
        assert_eq!(out, "1 List(1) 1 List(List(2)) in5 1\n");
    }
}

/// Definitions in a class nested in an object of a macro's argument are not mistaken for ones of
/// another type: `E.A` as the `MirroredMonoType` of `E.A`, an opaque type's value for the type.
#[test]
fn nested_classes_in_macro_arguments_keep_their_types() {
    let lib = r#"package nc
import scala.quoted.*

object M {
  inline def id[T](inline x: T): T = ${ impl[T]('x) }
  def impl[T: Type](x: Expr[T])(using Quotes): Expr[T] = x
}
"#;
    let call = r#"nc.M.id({
      enum E[+T] { case A(i: Int) extends E[Int]; case N }
      object O {
        opaque type T = Int
        object T { def apply(i: Int): T = i; def un(t: T): Int = t }
        class C { type X = String; val x: X = "s" }
        val c = new C; val y: c.X = c.x; val z: C#X = y
      }
      E.A(3).toString + O.T.un(O.T(4)) + O.z
    })"#;
    if let Some(out) = printed_beside("nested-classes-in-arguments", &[("M.scala", lib)], "", call) {
        assert_eq!(out, "A(3)4s\n");
    }
}
