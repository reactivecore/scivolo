//! Macros that take the classes of their class path apart through `quotes.reflect`, compiled into
//! a library and called from a program against it; their answers are dotty's.

use std::path::{Path, PathBuf};
use std::process::Command;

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
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let dir = root().join("tmp/jvm-test").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let code = format!("{defs}object Use {{ def main(args: Array[String]): Unit = println({call}) }}\n");
    let mut sources: Vec<PathBuf> = Vec::new();
    for (file, text) in lib.iter().copied().chain([("Use.scala", code.as_str())]) {
        let path = dir.join(file);
        std::fs::write(&path, text).expect("writing a source");
        sources.push(path);
    }
    let (use_file, lib_files) = sources.split_last().expect("Use.scala");
    let (lib_out, out) = (dir.join("lib"), dir.join("out"));
    compile(&[], &lib_out, lib_files);
    compile(&["--cp".as_ref(), lib_out.as_os_str()], &out, std::slice::from_ref(use_file));

    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let _ = std::fs::remove_dir_all(&dir);
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// Runs scivolo-jvm with options `args` on `files` into `out` and checks that it succeeds.
fn compile(args: &[&std::ffi::OsStr], out: &Path, files: &[PathBuf]) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.args(args).arg("-d").arg(out).args(files);
    let run = run.output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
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
