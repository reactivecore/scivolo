use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scivolo-jvm command compiling part of Scala's library, the rest from its published jar.
fn scalalib_part() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.args(["--scalalib", "--cp"]).arg(libs::scala_library().expect("Scala's library"));
    command
}

/// Runs scivolo-jvm on `source` into tmp/jvm-test/`name`.
fn compile(name: &str, source: &Path) -> (PathBuf, Output) {
    compile_all(name, &[source.to_owned()])
}

/// Runs scivolo-jvm on `sources` together into tmp/jvm-test/`name`.
fn compile_all(name: &str, sources: &[PathBuf]) -> (PathBuf, Output) {
    compile_against(name, sources, Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")))
}

/// Runs scivolo-jvm `command` on `sources` together into tmp/jvm-test/`name`.
fn compile_against(name: &str, sources: &[PathBuf], mut command: Command) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let run = command.arg("-d").arg(&out).args(sources).output();
    (out, run.expect("running scivolo-jvm"))
}

#[test]
fn type_check_errors_in_named_packages_give_dotty_s_hints() {
    runs_on_the_jvm("packagedtypecheckerrors", "p.Test");
}

/// A missing name applied to arguments gets dotty's hint, which names classes too.
#[test]
fn type_check_errors_of_called_missing_names_give_dotty_s_hints() {
    runs_on_the_jvm("calledtypecheckerrors", "p.Test");
}

/// A macro sees `typeCheckErrors`'s result as dotty's `List.apply[Error](errors*)`, its argument
/// a `Seq[Error]`, as ScalaTest's `assertCompiles` matches it.
#[test]
fn type_check_errors_give_macros_dotty_s_list_tree() {
    runs_on_the_jvm("typecheckerrorslist", "typecheckerrorslist");
}

/// `typeCheckErrors` shows types of packages in `scala` and `java.lang` by their full names (#1205).
#[test]
fn type_check_errors_name_nested_packages_in_full() {
    runs_on_the_jvm("listednames", "test");
}

/// `typeCheckErrors` lists a given missing for an argument of a given (#1203); dotty also shows the
/// search after the first sentence.
#[test]
fn type_check_errors_list_givens_missing_in_nested_searches() {
    runs_on_the_jvm("listednested", "test");
}

/// `typeCheckErrors` lists a given missing or ambiguous for an anonymous `using` parameter, which
/// dotty names `x$2` (#1203).
#[test]
fn type_check_errors_list_givens_missing_for_anonymous_parameters() {
    runs_on_the_jvm("listedanonymous", "test");
}

/// `typeCheckErrors` lists the mismatch of functions whose parameter type has open type variables
/// (#1173).
#[test]
fn type_check_errors_list_mismatched_functions_of_open_types() {
    runs_on_the_jvm("listedpipes", "test");
}

/// `typeCheckErrors` lists a mismatch inside an argument once or twice as dotty does, and that a
/// call with an erroneous argument lacks an argument for a parameter with a default (#1334);
/// `typeChecks` is false for an inferred type argument outside its bounds (#1347).
#[test]
fn type_check_errors_list_errors_inside_arguments_as_often_as_dotty() {
    runs_on_the_jvm("typecheckerrorsretyped", "Test");
}

/// `typeChecks` is false where the one given of a type needs a `NotGiven` of an implicit in
/// scope; `typeCheckErrors` lists the search that failed, as dotty words it.
#[test]
fn type_checks_fail_on_a_given_whose_not_given_argument_is_given() {
    runs_on_the_jvm("typechecksnotgiven", "typechecksnotgiven");
    runs_on_the_jvm("listednotgiven", "test");
}

/// `typeCheckErrors` lists a search that fails inside a lambda, a `summon` of an open type and a
/// search whose nested search is ambiguous (#1214); a message may word the search otherwise.
#[test]
fn type_check_errors_list_searches_in_lambdas_summons_and_nested_ambiguities() {
    runs_on_the_jvm("listedsearches", "test");
}

/// `typeCheckErrors` lists the mismatch of a call with implicit or no arguments at its start
/// (#1443).
#[test]
fn type_check_errors_list_mismatches_of_calls_with_implicit_arguments() {
    runs_on_the_jvm("listedgivenmismatch", "listedgivenmismatch");
}

/// An inline match folds an operation on inline calls in its selector (#1442); a parameter by name
/// of a constant type is evaluated at each use.
#[test]
fn inline_selectors_are_folded_and_constant_by_name_arguments_evaluated() {
    runs_on_the_jvm("foldedselectors", "foldedselectors");
}

/// `typeCheckErrors` lists a mismatch with the type variable of an expected type nested in an
/// argument by name with a `where:` clause (#1259), and one with the type of a generic call in a
/// `val` of another type (#1214).
#[test]
fn type_check_errors_list_mismatches_of_nested_type_variables() {
    runs_on_the_jvm("listedmismatchvars", "listedmismatchvars");
}

/// `typeChecks` is false for a summoned mirror whose expected type asks for other element types
/// (#1246) and for a named argument no parameter takes (#1252).
#[test]
fn type_checks_fail_on_mirrors_of_other_elements_and_unmatched_named_arguments() {
    runs_on_the_jvm("typechecksmirrorelems", "typechecksmirrorelems");
    runs_on_the_jvm("typechecksnamedargs", "typechecksnamedargs");
}

/// `typeChecks` is false where the givens of the implicit scope have type arguments of bounded
/// type parameters whose bounds the searched type argument does not conform to.
#[test]
fn type_checks_fail_where_bounded_type_parameters_cannot_supply() {
    runs_on_the_jvm("typechecksboundedparams", "typechecksboundedparams");
}

/// The implicit scope of a class nested in a trait, seen through an object read from TASTy,
/// holds its companion's implicits.
#[test]
fn implicits_of_an_inner_companion_through_an_object_of_tasty_are_found() {
    let lib = "package phlib\ntrait Wr[A] { def name: String }\ntrait Macros {\n  final class Placeholder\n  \
               object Placeholder {\n    implicit object W extends Wr[Placeholder] { def name = \"placeholder\" }\n  \
               }\n}\nobject Js extends Macros\nobject Lib {\n  def ph: Js.Placeholder = new Js.Placeholder\n}\n";
    let use_ = "import phlib.*\nobject Use {\n  def need[A](a: A)(using w: Wr[A]): String = w.name\n  \
                def main(args: Array[String]): Unit = println(need(Lib.ph))\n}\n";
    let sources = written("innercompanion-src", &[("Ph.scala", lib), ("Use.scala", use_)]);
    let (lib_out, compiled) = compile("innercompanion-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (_, compiled) = compile_against("innercompanion", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

/// An extension of `quotes.reflect` on a type a helper of TASTy gives through an instance's
/// path is called through that path.
#[test]
fn extensions_through_a_term_reference_path_are_qualified() {
    let lib = "package hl\nimport scala.quoted.*\ntrait Helper {\n  protected type Q <: Quotes\n  \
               protected val quotes: Q\n  import quotes.reflect.*\n  private given q: Q = quotes\n  \
               def tps(t: TypeRepr): Option[List[TypeRepr]] = Some(List(t))\n}\n";
    let use_ = "import scala.quoted.*\nimport hl.*\nobject Tm:\n  \
                def impl[T: Type](using q: Quotes): Expr[List[String]] = {\n    import q.reflect.*\n    \
                val helper = new Helper {\n      type Q = q.type\n      val quotes = q\n    }\n    \
                Expr(helper.tps(TypeRepr.of[T]).toList.flatten.map(_.show))\n  }\n";
    let sources = written("termrefpath-src", &[("H.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("termrefpath-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (_, compiled) = compile_against("termrefpath", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

/// A macro's `fieldMember` on a lambda parameter's symbol finds the field of the parameter's
/// class, as Play JSON's `Json.valueWrites` selects it.
#[test]
fn field_members_of_a_term_symbol_are_those_of_its_class() {
    let lib = "package fm\nimport scala.quoted.*\nobject M:\n  inline def fieldOf[A]: A => String = ${ impl[A] }\n  \
               def impl[A: Type](using Quotes): Expr[A => String] =\n    import quotes.reflect.*\n    \
               val name = TypeRepr.of[A].typeSymbol.caseFields.head.name\n    \
               '{ (in: A) => ${ val t = 'in.asTerm; t.select(t.symbol.fieldMember(name)).asExprOf[String] } }\n";
    let use_ = "case class P(name: String)\nobject U:\n  \
                def main(args: Array[String]): Unit = println(fm.M.fieldOf[P](P(\"x\")))\n";
    let sources = written("fieldmember-src", &[("M.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("fieldmember-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("fieldmember", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "x\n");
}

/// A macro answering `Symbol.requiredModule`, `requiredClass`, `requiredMethod` or
/// `requiredPackage` (`kind`) of `path` with the symbol's `fullName`, `isPackageDef` and `isTerm`.
const REQUIRED_LIB: &str = "package rq\nimport scala.quoted.*\nobject M:\n  \
    inline def req(inline kind: String, inline path: String): String = ${ impl('kind, 'path) }\n  \
    def impl(kind: Expr[String], path: Expr[String])(using Quotes): Expr[String] =\n    \
    import quotes.reflect.*\n    val p = path.valueOrAbort\n    val s = kind.valueOrAbort match\n      \
    case \"module\" => Symbol.requiredModule(p)\n      case \"class\" => Symbol.requiredClass(p)\n      \
    case \"method\" => Symbol.requiredMethod(p)\n      \
    case \"owner\" => Symbol.requiredPackage(p).owner\n      \
    case \"companion\" => Symbol.requiredPackage(p).companionModule\n      \
    case \"decls\" => Symbol.requiredPackage(p).declarations.headOption.getOrElse(Symbol.noSymbol)\n      \
    case _ => Symbol.requiredPackage(p)\n    Expr(s\"${s.fullName} ${s.isPackageDef} ${s.isTerm}\")\n";

/// `Symbol.requiredModule` and its siblings look a path up from the root package, as dotty's
/// `staticRef`: `Holder.Inner` of the empty package names a new package (#834), one of a named
/// package the object; a package's term names include those its package object inherits; a
/// package is its own `companionModule`.
#[test]
fn required_symbols_start_at_the_root_package() {
    let use_ = "package probe:\n  object Holder:\n    object Inner\n    type T = Int\nobject Holder:\n  \
                object Inner:\n    val a = 1\nclass K\npackage pob:\n  trait PoBase:\n    val inh = 5\n\
                package object po3 extends pob.PoBase\nobject U:\n  import rq.M.req\n  \
                def main(args: Array[String]): Unit =\n    println(req(\"module\", \"Holder.Inner\"))\n    \
                println(req(\"module\", \"probe.Holder.Inner\"))\n    println(req(\"class\", \"K\"))\n    \
                println(req(\"class\", \"probe.Holder.T\"))\n    println(req(\"package\", \"scala.collection\"))\n    \
                println(req(\"owner\", \"scala\"))\n    println(req(\"module\", \"po3.inh\"))\n    \
                println(req(\"companion\", \"scala\"))\n    \
                println(Holder.Inner.a)\n";
    let sources = written("requiredsymbols-src", &[("M.scala", REQUIRED_LIB), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("requiredsymbols-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("requiredsymbols", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "Holder.Inner true true\nprobe.Holder$.Inner false true\nK false false\n\
                    scala.Any false false\nscala.collection true true\n<root> true false\n\
                    pob.PoBase.inh false true\nscala true true\n1\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// `Symbol.requiredClass` finds a class nested in objects (#846) and `Symbol.requiredMethod` a
/// member of the term its path names, as dotty's `staticRef` (#838): of an object, of a nested
/// object, inherited by an object, a top-level def, a Java static, a `val`; a term name a package
/// lacks is a new package; a package `requiredMethod` or `requiredModule` answers is a term.
#[test]
fn required_symbols_select_members_of_objects() {
    let use_ = "package probe:\n  def topDef(i: Int): Int = i\n  trait Base:\n    def inh: Int = 1\n  \
                object Obj extends Base\n  object Holder:\n    val v = 1\n    class InC\n    \
                object Inner:\n      def f: Int = 2\n      class K\nobject U:\n  import rq.M.req\n  \
                def main(args: Array[String]): Unit =\n    println(req(\"class\", \"probe.Holder.InC\"))\n    \
                println(req(\"class\", \"probe.Holder.Inner.K\"))\n    \
                println(req(\"method\", \"scala.Predef.identity\"))\n    \
                println(req(\"method\", \"java.lang.Math.toRadians\"))\n    \
                println(req(\"method\", \"probe.topDef\"))\n    \
                println(req(\"method\", \"probe.Holder.Inner.f\"))\n    \
                println(req(\"method\", \"probe.Obj.inh\"))\n    println(req(\"method\", \"probe.Holder.v\"))\n    \
                println(req(\"method\", \"probe.nothing\"))\n    println(req(\"module\", \"scala\"))\n";
    let sources = written("requiredmembers-src", &[("M.scala", REQUIRED_LIB), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("requiredmembers-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("requiredmembers", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "probe.Holder$.InC false false\nprobe.Holder$.Inner$.K false false\n\
                    scala.Predef$.identity false true\njava.lang.Math$.toRadians false true\n\
                    probe.U$package$.topDef false true\nprobe.Holder$.Inner$.f false true\n\
                    probe.Base.inh false true\nprobe.Holder$.v false true\nprobe.nothing true true\n\
                    scala true true\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// `Symbol.requiredPackage` of a missing package, `requiredMethod` of an overloaded name, an error
/// in dotty, and the declarations of a package are refused.
#[test]
fn required_symbols_refuse_missing_packages_and_package_declarations() {
    let cases = [
        ("missing", "package", "nope.x", "Symbol.requiredPackage of a missing package"),
        ("decls", "decls", "scala", "the declarations or members of a package"),
        ("overloaded", "method", "scala.Predef.println", "Symbol.required* of an overloaded name"),
    ];
    let lib = written("requiredrefusals-src", &[("M.scala", REQUIRED_LIB)]);
    let (lib_out, compiled) = compile("requiredrefusals-lib", &lib[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for (name, kind, path, refusal) in cases {
        let use_ = format!("@main def u(): Unit = println(rq.M.req(\"{kind}\", \"{path}\"))\n");
        let sources = written(&format!("requiredrefusals-{name}"), &[("U.scala", &use_)]);
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        command.arg("--cp").arg(&lib_out);
        let (_, compiled) = compile_against(&format!("requiredrefusals-{name}-out"), &sources, command);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains(refusal), "{name}: {stderr}");
    }
}

/// A package answers the named member forms of `quotes.reflect` as dotty (#843): its objects,
/// top-level values, methods and type aliases, `scala`'s classes, aliases and subpackages (a
/// value among fields), the constructor proxy of a class without companion (quicklens's
/// `owner.fieldMember(name)`), no top-level method among its declarations; a class's
/// `memberType` is a declaration, its `typeMember` never an object class.
#[test]
fn package_members_by_name_are_dotty_s() {
    let lib = "package pk\nimport scala.quoted.*\nobject M:\n  inline def members[T, B]: String = ${ impl[T, B] }\n  \
               def impl[T: Type, B: Type](using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               val p = Symbol.requiredPackage(\"pk\")\n    val c = p.moduleClass\n    \
               val s = Symbol.requiredPackage(\"scala\")\n    val t = TypeRepr.of[T].typeSymbol\n    \
               val proxy = t.owner.fieldMember(t.name)\n    val b = TypeRepr.of[B].typeSymbol\n    \
               val col = s.fieldMember(\"collection\")\n    \
               Expr(List(c.fieldMember(\"M\"), p.fieldMember(\"topVal\"), c.typeMember(\"D\"), c.declaredMethod(\"top\"),\n      \
               p.methodMember(\"top\"), c.memberType(\"D\"), c.declaredField(\"M\"), c.declaredType(\"C\"),\n      \
               s.moduleClass.typeMember(\"Int\"), s.typeMember(\"List\"), s.moduleClass.declaredType(\"AnyRef\"),\n      \
               s\"${col.fullName} ${col.isTerm}\", defn.RootPackage.fieldMember(\"pk\").fullName,\n      \
               s\"$proxy ${proxy.flags.is(Flags.Module)}\", b.memberType(\"X\"), b.typeMember(\"X\"), b.typeMember(\"O$\")\n    \
               ).mkString(\" | \"))\n\ntype D = Int\ndef top: Int = 1\nval topVal: Int = 2\nclass C\n\
               class A:\n  type X = Int\n  object O\nclass B extends A\n";
    let use_ = "class Box(val x: Int)\nobject U:\n  \
                def main(args: Array[String]): Unit = println(pk.M.members[Box, pk.B])\n";
    let sources = written("packagemembers-src", &[("M.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("packagemembers-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("packagemembers", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "object M | val topVal | type D | List() | List(method top) | val <none> | object M | \
                    List(class C) | class Int | type List | List(type AnyRef) | scala.collection true | pk | \
                    object Box true | val <none> | type X | val <none>\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// Compiles macro library `lib` into tmp/jvm-test/`name`-lib, then `use_` against it, and runs
/// its object `main` on the JVM: the compilation's output and the run's, `None` without java or
/// where the compilation fails.
fn macro_use(name: &str, lib: &str, use_: &str, main: &str) -> (Output, Option<String>) {
    let sources = written(&format!("{name}-src"), &[("M.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile(&format!("{name}-lib"), &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against(name, &sources[1..], command);
    if !compiled.status.success() || Command::new("java").arg("-version").output().is_err() {
        return (compiled, None);
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
    (compiled, Some(String::from_utf8_lossy(&run.expect("running java").stdout).into_owned()))
}

/// A macro library listing the declarations of package `pl` (`what`), and its definitions: a
/// type alias, a method and a value at the top level, a class, a trait, a case class, objects with
/// and without a class, a nested class and an enum.
const LISTING_LIB: &str = "package pl\nimport scala.quoted.*\nobject M:\n  \
    inline def list(inline what: String): String = ${ impl('what) }\n  \
    def impl(what: Expr[String])(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
    val p = Symbol.requiredPackage(\"pl\")\n    val c = p.moduleClass\n    def kinds(ss: List[Symbol]) =\n      \
    ss.map(s => s.name + (if s.isPackageDef then \"/p\" else if s.isClassDef then \"/c\" else \"/v\")).mkString(\", \")\n    \
    val out = what.valueOrAbort match\n      case \"declarations\" => kinds(c.declarations)\n      \
    case \"value\" => kinds(p.declarations)\n      case \"fields\" => kinds(c.declaredFields)\n      \
    case \"types\" => kinds(c.declaredTypes)\n      case \"memberTypes\" => kinds(c.memberTypes)\n      \
    case \"methods\" => kinds(c.declaredMethods)\n      case \"fieldMembers\" => kinds(c.fieldMembers)\n      \
    case \"same\" => s\"${c.declarations == p.declarations} ${c.declarations.map(_.fullName).take(2)}\"\n      \
    case \"flags\" => c.declarations.filter(_.name == \"M\").map(_.flags.show).mkString(\", \")\n    \
    Expr(out)\n\ntype D = Int\ndef top: Int = 1\nval v: Int = 2\nclass C\ntrait T\n\
    case class K(i: Int)\nobject O\nclass A:\n  class B\nenum E:\n  case X, Y\n";

/// The declarations of a package of a directory are listed in dotty's order (#843): per class
/// file sorted by name the class, object and object class, those of nested classes and package
/// objects last; the class of an object, the object of a trait and the nested class are stubs,
/// whose name and kind answer and whose flags are refused. Expected lines from dotty 3.9.0.
#[test]
fn package_declarations_are_listed_in_dotty_s_order() {
    let calls = ["declarations", "value", "fields", "types", "memberTypes", "methods", "same"];
    let lines: Vec<String> = calls.iter().map(|w| format!("    println(pl.M.list(\"{w}\"))\n")).collect();
    let use_ = format!("object U:\n  def main(args: Array[String]): Unit =\n{}", lines.concat());
    let (compiled, run) = macro_use("packagelisting", LISTING_LIB, &use_, "U");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let all = "A/c, A/v, A$/c, C/c, C/v, C$/c, E/c, E/v, E$/c, K/c, K/v, K$/c, M/c, M/v, M$/c, O/c, O/v, \
               O$/c, T/c, T/v, T$/c, A$B/c, A$B/v, A$B$/c, E$$anon$1/c, E$$anon$1/v, E$$anon$1$/c, M$package/c, \
               M$package/v, M$package$/c";
    let fields = "A/v, C/v, E/v, K/v, M/v, O/v, T/v, A$B/v, E$$anon$1/v, M$package/v";
    let types = "A/c, A$/c, C/c, C$/c, E/c, E$/c, K/c, K$/c, M/c, M$/c, O/c, O$/c, T/c, T$/c, A$B/c, A$B$/c, \
                 E$$anon$1/c, E$$anon$1$/c, M$package/c, M$package$/c";
    let expected = format!("{all}\n{all}\n{fields}\n{types}\n{types}\n\ntrue List(pl.A, pl.A)\n");
    assert_eq!(run.as_deref().unwrap_or(&expected), expected);
    for (name, refusal) in
        [("fieldMembers", "the declarations or members of a package"), ("flags", "beyond its name")]
    {
        let use_ =
            format!("object U:\n  def main(args: Array[String]): Unit = println(pl.M.list(\"{name}\"))\n");
        let (compiled, _) = macro_use(&format!("packagelisting-{name}"), LISTING_LIB, &use_, "U");
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains(refusal), "{name}: {stderr}");
    }
}

/// The example of #843: a package's declarations, a field, a type and a method by name.
#[test]
fn package_declarations_answer_the_issue_s_example() {
    let lib = "package pm\nimport scala.quoted.*\nobject M:\n  inline def members(): String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               val c = Symbol.requiredPackage(\"pm\").moduleClass\n    \
               val decls = c.declarations.map(_.name).filter(n => n == \"M\" || n == \"top\" || n == \"D\").sorted\n    \
               Expr(s\"$decls ${c.fieldMember(\"M\")} ${c.typeMember(\"D\")} ${c.declaredMethod(\"top\")}\")\n\n\
               type D = Int\ndef top: Int = 1\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(pm.M.members())\n";
    let (compiled, run) = macro_use("packagemembersissue", lib, use_, "U");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let expected = "List(M, M) object M type D List()\n";
    assert_eq!(run.as_deref().unwrap_or(expected), expected);
}

/// The declarations of a package two directories hold list the first one's files, then the
/// second one's new ones, then each subpackage once in that order, as its value and its class.
/// Expected line from dotty 3.9.0.
#[test]
fn package_declarations_of_several_directories_list_their_subpackages() {
    let lib = "package ps\nimport scala.quoted.*\nobject M:\n  inline def list: String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               val c = Symbol.requiredPackage(\"ps\").moduleClass\n    \
               def show(ss: List[Symbol]) = ss.map(s => s\"${s.name}/${s.isPackageDef}/${s.isTerm}\").mkString(\", \")\n    \
               Expr(s\"${show(c.declarations)}; ${show(c.declaredFields)}; ${show(c.declaredTypes)}\")\n\n\
               package zz { class Z }\npackage b { class B }\n";
    let second = "package ps\nclass A\npackage a { class B }\npackage b { class C }\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(ps.M.list)\n";
    let sources = written("packagedirs-src", &[("M.scala", lib), ("A.scala", second), ("U.scala", use_)]);
    let (first_out, compiled) = compile("packagedirs-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&first_out);
    let (second_out, compiled) = compile_against("packagedirs-second", &sources[1..2], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&first_out).arg("--cp").arg(&second_out);
    let (out, compiled) = compile_against("packagedirs", &sources[2..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: skipped");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath =
        format!("{}:{}:{}:{}", out.display(), first_out.display(), second_out.display(), library.display());
    let run = Command::new("java").args(["-cp", &classpath, "U"]).output();
    let expected = "M/false/false, M/false/true, M$/false/false, A/false/false, A/false/true, A$/false/false, \
                    b/true/true, b/true/false, zz/true/true, zz/true/false, a/true/true, a/true/false; \
                    M/false/true, A/false/true, b/true/true, zz/true/true, a/true/true; \
                    M/false/false, M$/false/false, A/false/false, A$/false/false, b/true/false, zz/true/false, \
                    a/true/false\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// A macro library answering `Symbol.requiredModule`, `requiredClass` or `requiredMethod` (`kind`)
/// of `path` with accessor `acc` of the symbol.
const STUB_LIB: &str = "import scala.quoted.*\n\
    inline def probe(inline kind: String, inline path: String, inline acc: String): String =\n  \
    ${ probeImpl('kind, 'path, 'acc) }\n\
    def probeImpl(kind: Expr[String], path: Expr[String], acc: Expr[String])(using Quotes): Expr[String] =\n  \
    import quotes.reflect.*\n  val p = path.valueOrAbort\n  val s = kind.valueOrAbort match\n    \
    case \"module\" => Symbol.requiredModule(p)\n    case \"class\" => Symbol.requiredClass(p)\n    \
    case \"method\" => Symbol.requiredMethod(p)\n  def answer: Any = acc.valueOrAbort match\n    \
    case \"name\" => s.name\n    case \"fullName\" => s.fullName\n    case \"owner\" => s.owner.fullName\n    \
    case \"isPackageDef\" => s.isPackageDef\n    case \"isClassDef\" => s.isClassDef\n    \
    case \"isValDef\" => s.isValDef\n    case \"isTerm\" => s.isTerm\n    \
    case \"same\" => s == Symbol.requiredClass(p)\n    case \"toString\" => s.toString\n    \
    case \"flags\" => s.flags.show\n    case \"typeRef\" => s.typeRef.show\n    \
    case \"literal\" => Literal(IntConstant(s.hashCode)).show.nonEmpty\n  \
    Expr(s\"${acc.valueOrAbort} = $answer\")\n";

/// A name `Symbol.required*` does not find in an object, or a type name a package lacks, is a stub
/// symbol as dotty's (#840): its name, full name, owner and kind answer, a path below it keeps
/// it, `requiredClass` of such a path is `Any`; its flags and type are refused, an E111 or an
/// answer in dotty, but not a literal of its number. Expected lines from dotty 3.9.0.
#[test]
fn missing_required_symbols_are_stubs() {
    let probes = [
        ("class", "scala.Predef", "fullName"),
        ("class", "scala.Predef", "isPackageDef"),
        ("module", "scala.Predef.Nope", "fullName"),
        ("module", "scala.Predef.Nope", "owner"),
        ("module", "scala.Predef.Nope", "isValDef"),
        ("module", "scala.Predef.Nope", "isTerm"),
        ("module", "scala.Predef.Nope", "toString"),
        ("class", "scala.Nope", "name"),
        ("class", "scala.Nope", "isClassDef"),
        ("class", "scala.Nope", "same"),
        ("class", "scala.Nope", "toString"),
        ("module", "scala.Predef.Nope.Deeper", "fullName"),
        ("class", "scala.Predef.Nope.Deeper", "fullName"),
        ("class", "scala.Predef.Nope", "fullName"),
        ("method", "scala.Predef.nope", "fullName"),
        ("class", "scala.Nope", "literal"),
    ];
    let lines: Vec<String> =
        probes.iter().map(|(k, p, a)| format!("    println(probe(\"{k}\", \"{p}\", \"{a}\"))\n")).collect();
    let use_ = format!("object U:\n  def main(args: Array[String]): Unit =\n{}", lines.concat());
    let (compiled, run) = macro_use("stubsymbols", STUB_LIB, &use_, "U");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let expected = "fullName = scala.Predef\nisPackageDef = false\nfullName = scala.Predef$.Nope\n\
                    owner = scala.Predef$\nisValDef = true\nisTerm = true\ntoString = object Nope\nname = Nope\n\
                    isClassDef = true\nsame = false\ntoString = class Nope\nfullName = scala.Predef$.Nope\n\
                    fullName = scala.Any\nfullName = scala.Predef$.Nope\nfullName = scala.Predef$.nope\nliteral = true\n";
    assert_eq!(run.as_deref().unwrap_or(expected), expected);
    for acc in ["flags", "typeRef"] {
        let use_ = format!(
            "object U:\n  def main(args: Array[String]): Unit = println(probe(\"class\", \"scala.Nope\", \"{acc}\"))\n"
        );
        let (compiled, _) = macro_use(&format!("stubsymbols-{acc}"), STUB_LIB, &use_, "U");
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains("beyond its name"), "{acc}: {stderr}");
    }
}

/// A macro library listing the overloads `methodMember` gives, and asking the symbol of a value
/// for its fields; with classes declaring and inheriting overloads.
const OVERLOADS_LIB: &str = r#"package po
import scala.quoted.*
object O:
  inline def ov[T](inline n: String): String = ${ ovImpl[T]('n) }
  def ovImpl[T: Type](n: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def show(x: Symbol) = s"${x.owner.name}.${x.name}(${x.paramSymss.flatten.map(_.name).mkString(",")})"
    Expr(TypeRepr.of[T].typeSymbol.methodMember(n.valueOrAbort).map(show).mkString(" "))
  inline def vfields(inline x: Any): String = ${ vfieldsImpl('x) }
  def vfieldsImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def sym(t: Term): Symbol = t match
      case Inlined(_, _, b) => sym(b)
      case other => other.symbol
    Expr(sym(x.asTerm).fieldMembers.map(_.name).mkString(" "))
class Ov:
  def o(i: Int): Int = i
  def o(s: String): Int = 1
  def o(i: Int, j: Int): Int = i
trait B1:
  def o(i: Int): Int = 0
  def o(s: String): Int = 0
class Ov2 extends B1:
  override def o(s: String): Int = 1
  def o(d: Double): Int = 2
trait P1 { val a: Int = 1 }
trait P2 { val b: Int = 2 }
class Both extends P1 with P2
"#;

/// `methodMember` gives the overloads a class declares the last declared first, as dotty's
/// `Scope.denotsNamed` (#870); expected output from dotty 3.9.0.
#[test]
fn overloads_by_name_come_in_dotty_s_order() {
    let use_ = "import po.O.*\n@main def u(): Unit =\n  List(ov[po.Ov](\"o\"), ov[po.Ov2](\"o\"), \
                ov[List[Int]](\"lastIndexWhere\"), ov[List[Int]](\"indexOf\")).foreach(println)\n";
    let sources = written("overloadorder-src", &[("O.scala", OVERLOADS_LIB), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("overloadorder-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("overloadorder", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "u"]).output();
    let expected = "Ov.o(i,j) Ov.o(s) Ov.o(i)\nOv2.o(d) Ov2.o(s) B1.o(i)\n\
                    SeqOps.lastIndexWhere(p) LinearSeqOps.lastIndexWhere(p,end)\n\
                    SeqOps.indexOf(B,elem) SeqOps.indexOf(B,elem,from)\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// The fields of a value whose type is an intersection or a refinement are refused: dotty answers
/// those of each class, `a b` for `val v: P1 & P2`.
#[test]
fn members_of_values_of_no_class_are_refused() {
    let lib = written("noclassvalue-src", &[("O.scala", OVERLOADS_LIB)]);
    let (lib_out, compiled) = compile("noclassvalue-lib", &lib[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for (name, tpe) in [("and", "po.P1 & po.P2"), ("refined", "po.P1 { def z: Int }")] {
        let use_ =
            format!("object W:\n  val v: {tpe} = ???\n@main def u(): Unit = println(po.O.vfields(W.v))\n");
        let sources = written(&format!("noclassvalue-{name}"), &[("U.scala", &use_)]);
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        command.arg("--cp").arg(&lib_out);
        let (_, compiled) = compile_against(&format!("noclassvalue-{name}-out"), &sources, command);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        let refusal = "a member of a value whose type stands for no class";
        assert!(!compiled.status.success() && stderr.contains(refusal), "{name}: {stderr}");
    }
}

/// A macro library asking the symbol of a type for its type, field and method members of a name,
/// with aliases, abstract types and classes inheriting a member deferred and concrete.
const TYPE_MEMBERS_LIB: &str = r#"package p
import scala.quoted.*
object M:
  inline def all[T](inline name: String): String = ${ allImpl[T]('name) }
  def allImpl[T: Type](name: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val n = name.valueOrAbort
    val s = TypeRepr.of[T].typeSymbol
    def show(x: Symbol) =
      if x.isNoSymbol then "NoSymbol"
      else s"${x.owner.fullName}.${x.name}${if x.flags.is(Flags.Deferred) then "(d)" else ""}"
    val listed = s.methodMembers.filter(_.name == n).map(show) ++ s.fieldMembers.filter(_.name == n).map(show)
    val methods = s.methodMember(n).map(show).mkString("[", ",", "]")
    Expr(s"${s.name} $n: ${show(s.typeMember(n))} ${show(s.fieldMember(n))} $methods ${listed.mkString("[", ",", "]")}")
class A:
  type X = Int
  object O
  def f: Int = 1
type Al = A
type Ab <: A
type Al2 = Al
type L = List[Int]
trait U1 { def h: Int }
trait U2 { def h: Int = 2 }
abstract class Un2 extends U2 with U1
abstract class ReAb extends U2 { override def h: Int }
trait F1 { val x: Int }
trait F2 { val x: Int = 3 }
abstract class FF extends F2 with F1
"#;

/// The symbol of a type alias or an abstract type answers the members of the class it stands for
/// or is bounded by (#869), and of a deferred and a concrete inherited member of a name the
/// concrete one, by name and listed (#870); expected output from dotty 3.9.0.
#[test]
fn type_symbol_members_by_name_are_dotty_s() {
    let use_ = "object Op:\n  opaque type O = p.A\n\nobject U:\n  def tp[T] = p.M.all[T](\"toString\")\n  \
                def main(args: Array[String]): Unit =\n    \
                List(p.M.all[p.Al](\"X\"), p.M.all[p.Ab](\"O\"), p.M.all[p.Al](\"f\"), p.M.all[p.Al2](\"f\"),\n      \
                p.M.all[Op.O](\"f\"), tp[Int], p.M.all[p.L](\"head\"), p.M.all[Vector[Int]](\"head\"),\n      \
                p.M.all[p.Un2](\"h\"), p.M.all[p.ReAb](\"h\"), p.M.all[p.FF](\"x\")).foreach(println)\n";
    let sources = written("typesymmembers-src", &[("M.scala", TYPE_MEMBERS_LIB), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("typesymmembers-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("typesymmembers", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "Al X: p.A.X NoSymbol [] []\nAb O: NoSymbol p.A.O [] [p.A.O]\n\
                    Al f: NoSymbol NoSymbol [p.A.f] [p.A.f]\nAl2 f: NoSymbol NoSymbol [p.A.f] [p.A.f]\n\
                    O f: NoSymbol NoSymbol [p.A.f] [p.A.f]\n\
                    T toString: NoSymbol NoSymbol [scala.Any.toString] [scala.Any.toString]\n\
                    L head: NoSymbol NoSymbol [scala.collection.IterableOps.head] [scala.collection.IterableOps.head]\n\
                    Vector head: NoSymbol NoSymbol [scala.collection.immutable.Vector.head] \
                    [scala.collection.immutable.Vector.head]\nUn2 h: NoSymbol NoSymbol [p.U2.h] [p.U2.h]\n\
                    ReAb h: NoSymbol NoSymbol [p.ReAb.h(d)] [p.ReAb.h(d)]\nFF x: NoSymbol p.F2.x [] [p.F2.x]\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// A macro library asking a package or a class for a member by name, with package objects, an
/// export and nested classes to ask for.
const PACKAGE_MEMBERS_LIB: &str = r#"package pq:
  import scala.quoted.*
  object M:
    inline def one(inline pkg: String, inline op: String, inline name: String): String = ${ oneImpl('pkg, 'op, 'name) }
    inline def field[T](inline name: String): String = ${ fieldImpl[T]('name) }
    def show(using Quotes)(r: quotes.reflect.Symbol): String =
      if r.exists then s"$r@${r.owner.fullName}" else "none"
    def oneImpl(pkg: Expr[String], op: Expr[String], name: Expr[String])(using Quotes): Expr[String] =
      import quotes.reflect.*
      val p = Symbol.requiredPackage(pkg.valueOrAbort)
      val n = name.valueOrAbort
      val r = op.valueOrAbort match
        case "field" => p.fieldMember(n)
        case "type" => p.typeMember(n)
        case _ => p.methodMember(n).headOption.getOrElse(Symbol.noSymbol)
      Expr(show(r))
    def fieldImpl[T: Type](name: Expr[String])(using Quotes): Expr[String] =
      import quotes.reflect.*
      Expr(show(TypeRepr.of[T].typeSymbol.fieldMember(name.valueOrAbort)))

package object pqo:
  class PC
  object PO

package pqs:
  object Src:
    class EC

package object pqe:
  export pqs.Src.EC

package pqn:
  class Outer:
    class Inner
  trait Base:
    class CIn
  class Sub extends Base
  case class CC(i: Int)
"#;

/// A package answers as dotty (#843) the constructor proxy of a class of its package object as
/// `fieldMember`, no object class of a package object or of the unit as `typeMember("O$")`; a
/// class answers the constructor proxy of an inherited member class and a case class parameter
/// as `fieldMember`.
#[test]
fn package_object_and_unit_members_are_dotty_s() {
    let use_ = "package uq:\n  object UObj\n\nobject U:\n  def main(args: Array[String]): Unit =\n    \
                println(List(pq.M.one(\"pqo\", \"field\", \"PC\"), pq.M.one(\"pqo\", \"type\", \"PO$\"),\n      \
                pq.M.one(\"uq\", \"type\", \"UObj$\"), pq.M.field[pqn.Sub](\"CIn\"), pq.M.field[pqn.CC](\"i\"))\n      \
                .mkString(\" | \"))\n";
    let sources = written("pkgobjmembers-src", &[("M.scala", PACKAGE_MEMBERS_LIB), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("pkgobjmembers-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("pkgobjmembers", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "object PC@pqo.package$ | none | none | object CIn@pqn.Base | val i@pqn.CC\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// A package refuses the names whose members dotty makes without a definition (#843): the
/// forwarder of an exported class's constructor proxy (dotty: `method EC`), and the object
/// dotty's package loader enters for a nested class file (dotty: `object Outer$Inner`).
#[test]
fn package_members_without_definition_are_refused() {
    let cases = [
        ("exported", "\"pqe\", \"method\", \"EC\"", "the constructor proxy forwarder of a class"),
        ("nested", "\"pqn\", \"field\", \"Outer$Inner\"", "a package member dotty enters for a class file"),
    ];
    let lib = written("pkgmemberrefusals-src", &[("M.scala", PACKAGE_MEMBERS_LIB)]);
    let (lib_out, compiled) = compile("pkgmemberrefusals-lib", &lib[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for (name, args, refusal) in cases {
        let use_ = format!("@main def u(): Unit = println(pq.M.one({args}))\n");
        let sources = written(&format!("pkgmemberrefusals-{name}"), &[("U.scala", &use_)]);
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        command.arg("--cp").arg(&lib_out);
        let (_, compiled) = compile_against(&format!("pkgmemberrefusals-{name}-out"), &sources, command);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains(refusal), "{name}: {stderr}");
    }
}

/// `Symbol.tree` of a class member of the unit is made from its symbol, as dotty does without
/// `-Yretain-trees`: a case class's constructor returns the class, not `Unit`, and only its
/// inline members keep their right-hand sides; `Symbol.children` names each child once also after
/// earlier expansions made trees of them.
#[test]
fn trees_of_class_members_of_the_unit_are_made_from_their_symbols() {
    let lib = "package tp\nimport scala.quoted.*\nobject M:\n  inline def names[A]: List[String] = ${ impl[A] }\n  \
               def impl[A: Type](using q: Quotes): Expr[List[String]] =\n    import q.reflect.*\n    \
               val children = TypeRepr.of[A].classSymbol.get.children.map(_.tree)\n    \
               Expr(children.collect { case cd: ClassDef =>\n      \
               val rhs = cd.body.collect { case d: DefDef if d.name.endsWith(\"ce\") => s\" ${d.name}=${d.rhs.isDefined}\" }\n      \
               cd.constructor.returnTpt.tpe.show + rhs.sorted.mkString })\n";
    let use_ = "object Fam {\n  sealed trait S\n  case class C(i: Int) extends S {\n    def once: Int = i\n    \
                inline def twice: Int = i * 2\n  }\n  case class D(s: String) extends S\n}\n\
                object U:\n  def main(args: Array[String]): Unit =\n    println(tp.M.names[Fam.S])\n    \
                println(tp.M.names[Fam.S])\n";
    let sources = written("symboltree-src", &[("M.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("symboltree-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("symboltree", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let expected = "List(Fam.C once=false twice=true, Fam.D)\n".repeat(2);
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// `Printer.TreeShortCode` shows types without their prefixes, `TreeCode` with them.
#[test]
fn tree_short_code_shows_types_without_prefixes() {
    runs_on_the_jvm("treeshortcode", "treeshortcode");
}

/// The setter of a `var` parameter is called through a generic trait's setter (#765).
#[test]
fn setters_of_class_parameters_implement_generic_ones() {
    runs_on_the_jvm("paramsetters", "Paramsetters");
}

/// The variables of classes and traits with a `@targetName` are initialized and assigned, which
/// dotty loses (#936).
#[test]
fn variables_with_target_names_are_assigned() {
    runs_on_the_jvm("targetnamevars", "Targetnamevars");
}

/// Value classes as results of `synchronized`, boxed as dotty leaves them (#1113).
#[test]
fn synchronized_returns_value_classes() {
    runs_on_the_jvm("syncvalue", "syncvalue");
}

/// A cast to a refinement of a value class unboxes the class: `new K(s).asInstanceOf[K { type V = Int }]`
/// threw a `ClassCastException` (found by jsoniter-scala's tests).
#[test]
fn refined_value_classes_are_unboxed_by_casts() {
    runs_on_the_jvm("refinedvalueclass", "Test");
}

/// Boxed value classes under a `try`, at the end of a block or ascribed among them (#1114).
#[test]
fn boxed_value_classes_wait_under_a_try() {
    runs_on_the_jvm("boxedoperands", "boxedoperands");
}

/// The values of a trait beside methods of their names, a handwritten `x_=` among them, and
/// overridden by values of narrower types (#936).
#[test]
fn trait_values_beside_overloads_and_narrower_ones_are_initialized() {
    runs_on_the_jvm("traitvalues", "Traitvalues");
}

/// The trait setter of a value named as another of the class at run time is refused, as by dotty
/// ("Failure to disambiguate overloaded reference"), else it stored in the field of the other.
#[test]
fn trait_setters_of_one_of_two_values_with_one_run_time_name_are_refused() {
    let text = "import scala.annotation.targetName\ntrait T1 { @targetName(\"b\") val y: Int = 1 }\n\
                trait T2 { val b: String = \"s\" }\nclass C extends T1, T2\n";
    let sources = written("onesettername-src", &[("C.scala", text)]);
    let (_, compiled) = compile("onesettername", &sources[0]);
    let errors = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && errors.contains("a trait's value named b as another"), "{errors}");
}

/// A class mixing in a trait compiled before gets the trait setters of its values with a
/// `@targetName`, variables included, which the trait's initializer calls (#936).
#[test]
fn values_with_target_names_of_library_traits_are_initialized() {
    let lib = "import scala.annotation.targetName\ntrait T {\n  @targetName(\"b\") var y = 2\n  \
               @targetName(\"w\") val v = 3\n  @targetName(\"p\") private var z = 4\n  \
               def up(): Int = { z += 1; y += 1; z }\n}\n";
    let use_ = "class A extends T\nobject U:\n  def main(args: Array[String]): Unit =\n    val a = new A\n    \
                print((a.y, a.v))\n    a.y = 5\n    println((a.up(), a.y))\n";
    let sources = written("targetnames-src", &[("T.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile("targetnames-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("targetnames", &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "(2,3)(5,6)\n");
}

/// A scivolo-jvm command that finds no library jar but those copied from `jars` into
/// tmp/jvm-test/`name`-libs.
fn only_with(name: &str, jars: &[PathBuf]) -> Command {
    let libs = root().join(format!("tmp/jvm-test/{name}-libs"));
    let _ = std::fs::remove_dir_all(&libs);
    std::fs::create_dir_all(&libs).expect("the libs directory");
    for jar in jars {
        std::fs::copy(jar, libs.join(jar.file_name().expect("a file name"))).expect("copying a jar");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env("SCIVOLO_LIBS", &libs).env("COURSIER_CACHE", &libs).env("HOME", &libs);
    command
}

/// Compiles the `.scala` files of tests/jvm/`name` in one run and runs it on `java -Xverify:all`
/// in the en-US locale when that is on the PATH.
fn runs_on_the_jvm(name: &str, main: &str) {
    runs_compiled_by(name, main, Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")));
}

/// Compiles tests/jvm/`name` with scivolo-jvm `command` and runs it as `runs_on_the_jvm` does.
fn runs_compiled_by(name: &str, main: &str, command: Command) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm").join(name);
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("a test directory")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    sources.sort();
    let (out, compiled) = compile_against(name, &sources, command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let locale = ["-Duser.language=en", "-Duser.country=US"];
    let run = Command::new("java")
        .args(["-Xverify:all"])
        .args(locale)
        .args(["-cp", &classpath, main])
        .output()
        .expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{name}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}

#[test]
fn java_interfaces_read_from_class_files_are_parents_called_with_no_arguments() {
    runs_on_the_jvm("javainterfaceparents", "javainterfaceparents");
}

#[test]
fn using_arguments_of_implicit_clauses_leave_the_others_implicit() {
    runs_on_the_jvm("implicitclauseargs", "implicitclauseargs");
}

#[test]
fn operations_of_ops_any_select_givens_and_members() {
    runs_on_the_jvm("anyops", "anyops");
}

#[test]
fn structural_members_of_a_type_parameter_s_bound_are_called() {
    runs_on_the_jvm("structuralbounds", "structuralbounds");
}

#[test]
fn structural_members_of_bounds_naming_paths_and_vals_are_read() {
    runs_on_the_jvm("structuralpaths", "structuralpaths");
}

#[test]
fn structural_members_of_recursive_bounds_and_outer_parameters_are_read() {
    runs_on_the_jvm("structuralrecbound", "structuralrecbound");
}

#[test]
fn structural_members_of_recursive_bounds_over_class_type_members_are_read() {
    runs_on_the_jvm("structuralclassmember", "structuralclassmember");
}

#[test]
fn refinements_of_intersections_name_the_members_of_their_parts() {
    runs_on_the_jvm("andrefinements", "andrefinements");
}

#[test]
fn structural_members_of_a_bound_of_a_bound_are_read() {
    runs_on_the_jvm("boundbounds", "boundbounds");
}

#[test]
fn implicit_candidates_complete_the_members_their_refinements_name() {
    runs_on_the_jvm("givenclassmembers", "givenclassmembers");
}

#[test]
fn several_can_equal_givens_of_the_library_take_one() {
    runs_on_the_jvm("canequalgivens", "canequalgivens");
}

#[test]
fn programs_compile_without_scala_native_jars() {
    let command = only_with("withoutnativelib", &[libs::scala_library().expect("Scala's library")]);
    runs_compiled_by("withoutnativelib", "withoutnativelib", command);
}

#[test]
fn objects_monitor_methods_are_final() {
    for (name, member) in [("overridewait", "wait"), ("overridenotify", "notifyAll")] {
        let code = format!("class Lock:\n  override def {member}(): Unit = ()\n");
        let sources = written(&format!("{name}-src"), &[("lock.scala", &code)]);
        let (_, run) = compile(name, &sources[0]);
        let stderr = String::from_utf8_lossy(&run.stderr);
        let error = format!("cannot override final member method {member} in class Object");
        assert!(!run.status.success() && stderr.contains(&error), "{stderr}");
    }
}

/// Conversions to a class with a protected member and to one with a public member of the selected
/// name are ambiguous, as in dotty.
#[test]
fn conversions_to_protected_and_public_members_are_ambiguous() {
    let code = "import scala.language.implicitConversions\n\
        class A:\n  protected def foo: Int = 1\nclass B:\n  def foo: Int = 2\nclass X\n\
        given Conversion[X, A] = _ => new A\ngiven Conversion[X, B] = _ => new B\n\
        @main def amb(): Unit = println(X().foo)\n";
    let sources = written("protectedviews-src", &[("amb.scala", code)]);
    let (_, run) = compile("protectedviews", &sources[0]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("ambiguous"), "{stderr}");
}

/// Conversions to a JDK class with a protected member, `ArrayList.removeRange` or
/// `Thread.clone`, and to one with a public member of the selected name are ambiguous, as in
/// dotty (E007).
#[test]
fn conversions_to_protected_jdk_and_public_members_are_ambiguous() {
    let cases = [
        (
            "protectedjdkrange",
            "class P:\n  def removeRange(from: Int, to: Int): String = s\"P.removeRange $from $to\"\n\
             implicit def toList(x: X): java.util.ArrayList[String] = java.util.ArrayList[String]()\n",
            "X().removeRange(0, 0)",
        ),
        (
            "protectedjdkclone",
            "class P:\n  override def clone(): String = \"P.clone\"\n\
             implicit def toThread(x: X): Thread = Thread()\n",
            "X().clone()",
        ),
    ];
    for (name, defs, call) in cases {
        let code = format!(
            "import scala.language.implicitConversions\nclass X\n{defs}\
             implicit def toP(x: X): P = P()\n@main def {name}(): Unit = println({call})\n"
        );
        let sources = written(&format!("{name}-src"), &[(&format!("{name}.scala"), &code)]);
        let (_, run) = compile(name, &sources[0]);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success() && stderr.contains("ambiguous"), "{name}: {stderr}");
    }
}

/// A match type on a type parameter stays stuck, as in dotty, when the case gives it a GADT lower
/// bound only, an upper bound no case is disjoint from, or no GADT bound.
#[test]
fn match_types_stay_stuck_without_a_disjoint_gadt_upper_bound() {
    let swap = "type Swap[X] = X match\n  case String => Int\n  case Int => String\n";
    let cases = [
        (
            "gadtlower",
            "sealed trait G[+A]\ncase object GI extends G[Int]\n",
            "case GI => val r: String = e; r",
        ),
        (
            "gadtunion",
            "sealed trait G[-A]\ncase object GI extends G[Int | String]\n",
            "case GI => val r: String = e; r",
        ),
        ("gadtnone", "sealed trait G[-A]\ncase object GI extends G[Int]\n", "case _ => val r: String = e; r"),
    ];
    for (name, tag, case) in cases {
        let code = format!("{tag}{swap}def f[T](g: G[T], e: Swap[T]): String = g match\n  {case}\n");
        let sources = written(&format!("{name}-src"), &[("stuck.scala", &code)]);
        let (_, run) = compile(name, &sources[0]);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success() && stderr.contains("stuck.scala:7:"), "{name}: {stderr}");
    }
}

/// Whether the TASTy of `def f(x: <param>) = i(x.getClass)`, its `Class[?]` converted by a given
/// `Show[Class[?]]` under `-Yexplicit-nulls`, names `<FromJavaObject>`.
fn captured_class_names_from_java_object(name: &str, param: &str) -> bool {
    let code = format!(
        "//> using options -Yexplicit-nulls\nimport scala.language.implicitConversions\n\
         object Fmt:\n  opaque type Shown = Any\n  trait Show[-T]:\n    def show(x: T): Shown\n  \
         given toShown[T](using s: Show[T]): Conversion[T, Shown] = s.show(_)\n  \
         given Show[Class[?]] = x => x.getName\n  def i(args: Shown*): String = args.mkString\n\
         class Tree\nimport Fmt.{{*, given}}\nobject Cls:\n  def f(x: {param}): String = i(x.getClass)\n"
    );
    let sources = written(&format!("{name}-src"), &[("cls.scala", &code)]);
    let (out, compiled) = compile(name, &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let tasty = std::fs::read(out.join("Cls.tasty")).expect("Cls.tasty");
    let bound = b"<FromJavaObject>";
    tasty.windows(bound.len()).any(|w| w == bound)
}

#[test]
fn captured_wildcards_of_class_file_classes_drop_object_bounds_they_conform_to() {
    assert!(
        !captured_class_names_from_java_object("capturedtree", "Tree"),
        "TypeBox[Nothing, Tree & <FromJavaObject>]"
    );
}

#[test]
fn captured_wildcards_of_class_file_classes_take_object_bounds_over_any() {
    assert!(captured_class_names_from_java_object("capturedany", "Any"), "TypeBox[Nothing, Any]");
}

/// A method whose parameters take more than 254 slots, `Long`s two each, is refused (dotty:
/// "Platform restriction: a parameter list's length cannot exceed 254").
#[test]
fn a_method_with_more_than_254_parameter_slots_is_refused() {
    let params: Vec<String> = (0..128).map(|i| format!("p{i}: Long")).collect();
    let code = format!("object Wide:\n  def f({}): Long = p0\n", params.join(", "));
    refuses("wideparams", &code, "a parameter list of more than 254 slots on the JVM");
}

#[test]
fn a_new_array_of_an_applied_higher_kinded_parameter_without_a_class_tag_is_refused() {
    let code = "object Hknotag:\n  def make[F[_]](n: Int): Array[F[Int]] = new Array[F[Int]](n)\n";
    refuses("hknotag", code, "new Array of an element erased to Object without a ClassTag in scope");
}

#[test]
fn an_override_of_a_jdk_generic_array_method_matching_nothing_is_rejected() {
    let code = "class Coll[E] extends java.util.AbstractCollection[E]:\n  \
                def iterator(): java.util.Iterator[E] = null\n  def size(): Int = 0\n  \
                override def toArray[T](a: Array[T]): Array[T] = a\n";
    refuses(
        "jdkarrayoverride",
        code,
        "method toArray has a different signature than the overridden declaration",
    );
}

#[test]
fn an_imported_jdk_class_beside_an_outer_definition_of_its_name_is_ambiguous() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Outer:\n  object StringBuilder:\n    def apply(s: String): String = \"outer\"\n  \
                object Inner:\n    import java.lang.StringBuilder\n    def run = StringBuilder(\"a\")\n";
    refuses("jdkproxyouter", code, "ambiguous reference");
}

/// The implementation of the super accessor of `scala.collection.mutable.Cloneable`, read from
/// the standard library's TASTy, is `ACC_SYNTHETIC`, as dotty's.
#[test]
fn super_accessors_of_standard_library_traits_are_synthetic() {
    let code = "class Clones extends scala.collection.mutable.Cloneable[Clones]\n";
    let sources = written("libsuper-src", &[("libsuper.scala", code)]);
    let (out, compiled) = compile("libsuper", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = classfile::read(&std::fs::read(out.join("Clones.class")).expect("Clones.class")).unwrap();
    let accessor = class.methods.iter().find(|m| m.name == "scala$collection$mutable$Cloneable$$super$clone");
    assert_eq!(
        accessor.expect("the super accessor").access,
        classfile::ACC_PUBLIC | classfile::ACC_SYNTHETIC
    );
}

/// A super accessor through prefix `other.Views` whose capture set names the enclosing
/// `Outer.this`, which dotty writes as `{other}`, is refused.
#[test]
fn a_super_accessor_capturing_an_enclosing_this_through_another_prefix_refused() {
    let source = root().join("tests/jvm/refused/supercaptures.scala");
    let (_, compiled) = compile("supercaptures", &source);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let refusal = "a capture set that refers to other than static definitions";
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
}

#[test]
fn a_file_of_a_unit_compiles_as_alone() {
    let dir = root().join("tests/jvm/units");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("a test directory")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    sources.sort();
    let (unit, compiled) = compile_all("units-unit", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (alone, compiled) = compile("units-alone", &dir.join("words.scala"));
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let classes = std::fs::read_dir(alone.join("units")).expect("the classes of words.scala");
    for class in classes {
        let name = class.expect("a directory entry").file_name();
        let bytes = |out: &Path| std::fs::read(out.join("units").join(&name)).expect("a class file");
        assert!(bytes(&unit) == bytes(&alone), "{name:?} differs");
    }
}

#[test]
fn lambdas_of_static_methods_take_dottys_names() {
    let source = root().join("tests/jvm/staticlocals/staticlocals.scala");
    let (out, compiled) = compile("staticlocals-names", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Staticval$.class")).expect("Staticval$.class");
    let name = b"Staticval$$_$_$$anonfun$1";
    assert!(class.windows(name.len()).any(|w| w == name), "dotty's name Staticval$$_$_$$anonfun$1");
}

#[test]
fn methods_of_over_32_kib_take_wide_jumps() {
    let (out, compiled) = compile("widejumps", &root().join("tests/jvm/widejumps/widejumps.scala"));
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let Ok(javap) = Command::new("javap").arg("-c").arg(out.join("Widejumps$.class")).output() else {
        eprintln!("no javap on the PATH: code size not checked");
        return;
    };
    let code = String::from_utf8_lossy(&javap.stdout);
    let run = code.split("\n\n").find(|m| m.contains(" run(boolean, int);")).expect("the method run");
    let offsets = run.lines().filter_map(|l| l.trim().split_once(':')?.0.parse::<usize>().ok());
    assert!(offsets.max().expect("run's code") > i16::MAX as usize, "run's code is under 32 KiB");
}

#[test]
fn null_casts_to_objects_keep_their_checkcast_as_dotty() {
    let source = root().join("tests/jvm/nullsingletoncasts/nullsingletoncasts.scala");
    let (out, compiled) = compile("nullsingletoncasts", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let Ok(javap) = Command::new("javap").arg("-c").arg(out.join("Casts$.class")).output() else {
        eprintln!("no javap on the PATH: casts not checked");
        return;
    };
    let code = String::from_utf8_lossy(&javap.stdout);
    for (method, cast) in [
        ("union", true),
        ("inter", true),
        ("single", true),
        ("caseObj", true),
        ("term", false),
        ("lit", false),
        ("unionTerm", false),
        ("bounded", true),
        ("local", true),
    ] {
        let body = code.split("\n\n").find(|m| m.contains(&format!(" {method}();"))).expect(method);
        assert_eq!(body.contains("checkcast"), cast, "{method}: {body}");
    }
}

#[test]
fn unboxed_values_over_unit_stay_boxed_units_as_dotty() {
    let source = root().join("tests/jvm/tastylib/unitvalueclasses.scala");
    let (out, compiled) = compile("unitvalueclasses", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = out.join("scala/probe/UnitValue$.class");
    let Ok(javap) = Command::new("javap").arg("-c").arg(class).output() else {
        eprintln!("no javap on the PATH: equals not checked");
        return;
    };
    let code = String::from_utf8_lossy(&javap.stdout);
    let equals = code.split("\n\n").find(|m| m.contains(" equals$extension(")).expect("equals$extension");
    assert!(!equals.contains("BoxedUnit.UNIT"), "{equals}");
}

/// The binder of a `BoxedUnit` pattern reads the `Unit` scrutinee, not the constant (#866).
#[test]
fn a_boxed_unit_binder_reads_the_scrutinee() {
    let source = root().join("tmp/jvm-test/UnitBinder.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "object UnitBinder:\n  def boxed(x: Unit): Any = x match\n    \
                case v: scala.runtime.BoxedUnit => v\n    case _ => 1\n";
    std::fs::write(&source, code).expect("writing");
    let (out, compiled) = compile("unitbinder", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let Ok(javap) = Command::new("javap").arg("-c").arg(out.join("UnitBinder$.class")).output() else {
        eprintln!("no javap on the PATH: boxed not checked");
        return;
    };
    let code = String::from_utf8_lossy(&javap.stdout);
    let boxed = code.split("\n\n").find(|m| m.contains(" boxed(")).expect("boxed");
    assert!(!boxed.contains("BoxedUnit.UNIT"), "{boxed}");
}

#[test]
fn a_macro_call_runs_over_the_macro_classpath() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let jar = root().join("tests/macros/lib/macros.jar");
    let source = root().join("tmp/jvm-test/MacroCall.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "object MacroCall:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let out = root().join("tmp/jvm-test/macrocall");
    let compile = |macro_cp: &[&Path]| {
        let _ = std::fs::remove_dir_all(&out);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        cmd.arg("--cp").arg(&jar);
        macro_cp.iter().for_each(|p| _ = cmd.arg("--macro-cp").arg(p));
        cmd.arg("-d").arg(&out).arg(&source).output().expect("running scivolo-jvm")
    };
    let compiled = compile(&[&jar]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "MacroCall"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
}

/// A quote defining values spliced both into a tree `changeOwner` moves into a method and beside
/// it keeps its owner beside it (#861), and so does the tree `changeOwner` is called on, a quote or
/// an argument (#902), whose copy has symbols of its own; a tree walk of a quote finds the
/// definitions of the quotes filling its holes (#919): the program over `macrolib.OwnedFills`
/// of macros-jvm.jar prints what dotty's does, the macros run from TASTy.
#[test]
fn quotes_with_filled_holes_own_their_fillings() {
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: skipped");
    }
    let sources = [root().join("tests/macros/OwnedFills.scala")];
    let jar = root().join("tests/macros/lib/macros-jvm.jar");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&jar);
    let (out, compiled) = compile_against("sharedfills", &sources, command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "ownedFills"]).output();
    let expected = "(63,42,84)\n42\n36\n14\n8\n126\n\
                    g of f, p of g, q of g; g of macro, p of g, q of g; false; g of f, p of g, q of g\n\
                    68\na of macro\nb of macro, c of b, d of macro, c of d\n\
                    e of macro, m of e, p of m, q of m, c of q\nb of macro, i of b\n\
                    $anonfun of macro, p of $anonfun, z of $anonfun\nc of macro\nc of b\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// `macrolib.Rpc` of tests/macros/lib/macros.jar lets a value in a method of a class
/// `Symbol.newClass` made and selects on a spliced `Expr[Box[T]]`: both print 42, as dotty's.
#[test]
fn reflect_lets_and_spliced_selections_run() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let jar = root().join("tests/macros/lib/macros.jar");
    let source = root().join("tmp/jvm-test/RpcCall.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "@scala.annotation.experimental object RpcCall:\n  def main(args: Array[String]) =\n    \
                println(macrolib.Rpc.make().run())\n    \
                println(macrolib.Rpc.unbox(new macrolib.Box[String] { def get = \"42\" }))\n";
    std::fs::write(&source, code).expect("writing");
    let out = root().join("tmp/jvm-test/rpccall");
    let _ = std::fs::remove_dir_all(&out);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let compiled = cmd.arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source).output().expect("scivolo-jvm");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "RpcCall"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "42\n42\n");
}

/// A package's value and its package class are two symbols in a macro, as dotty's (#839): the
/// value of `Symbol.requiredPackage`, of a quoted qualifier, `defn.RootPackage`, `defn.ScalaPackage`
/// and a package's `companionModule` is a term with the flags of a lazy module value, its
/// `moduleClass` a class, the `typeSymbol` of a reference to it. The members of a package and
/// taking apart the `typeRef` of a package value, where dotty throws, are refused.
#[test]
fn package_values_are_terms_with_module_value_flags() {
    let lib = "package pv\nimport scala.quoted.*\nobject M:\n  inline def info(): String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               def line(s: Symbol) = s\"$s ${s.isClassDef} ${s.isTerm} ${s.isValDef} ${s.owner.isNoSymbol} ${s.flags.show}\"\n    \
               val p = Symbol.requiredPackage(\"scala.collection\")\n    \
               val q = '{ scala.collection.immutable.Nil }.asTerm.underlyingArgument match\n      \
               case Select(q, _) => q.symbol\n      case _ => Symbol.noSymbol\n    \
               val qt = '{ scala.collection.immutable.Nil }.asTerm.underlyingArgument match\n      \
               case Select(q, _) => q.tpe.typeSymbol\n      case _ => Symbol.noSymbol\n    \
               val all = List(p, p.moduleClass, q, defn.RootPackage, defn.RootClass.companionModule, \
               defn.EmptyPackageClass.companionModule, defn.ScalaPackage, defn.ScalaPackageClass)\n    \
               Expr((all.map(line) :+ s\"${p.moduleClass.companionModule == p} ${p == p.moduleClass} ${p.termRef.typeSymbol} $qt\").mkString(\"\\n\"))\n  \
               inline def members(): Int = ${ membersImpl }\n  \
               def membersImpl(using Quotes): Expr[Int] =\n    import quotes.reflect.*\n    \
               Expr(Symbol.requiredPackage(\"scala\").moduleClass.typeMembers.size)\n  \
               inline def classRef(): String = ${ classRefImpl }\n  \
               def classRefImpl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               Symbol.requiredPackage(\"scala\").typeRef match\n      case TypeRef(_, n) => Expr(n)\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(pv.M.info())\n";
    let members = "object V:\n  def main(args: Array[String]): Unit = println(pv.M.members())\n";
    let class_ref = "object W:\n  def main(args: Array[String]): Unit = println(pv.M.classRef())\n";
    let files = [("M.scala", lib), ("U.scala", use_), ("V.scala", members), ("W.scala", class_ref)];
    let sources = written("packagevalues-src", &files);
    let (lib_out, compiled) = compile("packagevalues-lib", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let refusals =
        [(2, "the declarations or members of a package"), (3, "Symbol.typeRef of a package value")];
    for (i, refusal) in refusals {
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        command.arg("--cp").arg(&lib_out);
        let (_, refused) = compile_against("packagevalues-refused", &sources[i..=i], command);
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(!refused.status.success() && message.contains(refusal), "{message}");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against("packagevalues", &sources[1..2], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: not run");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    let value = "Flags.Final | Flags.JavaDefined | Flags.Lazy | Flags.Module | Flags.Package | Flags.StableRealizable";
    let class = "Flags.Final | Flags.JavaDefined | Flags.Module | Flags.Package";
    let expected = format!(
        "object collection false true true false {value}\nmodule class collection true false false false {class}\n\
         object immutable false true true false {value}\nobject _root_ false true true true {class}\n\
         object <root> false true true true {value}\nobject <empty> false true true false {value}\n\
         object scala false true true false {value}\nmodule class scala true false false false {class}\n\
         true false module class collection module class immutable\n"
    );
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
}

/// `typeRef` and `termRef` of a package class and value, `This` of the class and `Ref` of the value
/// (#844) are the types dotty has, told apart by the extractors, `show` and `==`; code selecting
/// from `This` and `Ref` runs, also a method of the package object, where dotty's fails
/// (docs/upstream-bugs.md 68).
#[test]
fn package_references_are_dotty_s() {
    let lib = std::fs::read_to_string(root().join("tests/macros/PackageTypes.scala"));
    let use_ = "object U:\n  def main(args: Array[String]): Unit =\n    println(pt.M.refs(0))\n    \
                println(pt.M.refs(1))\n    println(pt.M.refs(2))\n    println(pt.M.refs(3))\n    \
                println(pt.M.types())\n    println(pt.M.ownX())\n    println(pt.M.topLevelOf2())\n";
    let Some(out) = macro_output("packagetypes", &lib.expect("the macros"), use_) else { return };
    let (scala, class) = ("ThisType(TypeRef(NoPrefix,module class scala))", "module class collection");
    let expected = [
        "TypeRef collection scala.collection <root>".to_owned(),
        "scala.collection scala.collection".to_owned(),
        "collection.this".to_owned(),
        "scala.collection".to_owned(),
        format!("TypeRef({scala},{class}) scala.collection {class} val <none> {class} false List({class})"),
        format!("TypeRef({scala},object collection) scala.collection object collection val <none> {class} false List({class})"),
        format!("TermRef({scala},object collection) scala.collection {class} object collection {class} true List({class})"),
        format!("TermRef({scala},{class}) scala.collection {class} {class} {class} true List({class})"),
        format!("ThisType(TypeRef(NoPrefix,{class})) scala.collection {class} object collection {class} true List({class})"),
        format!("TermRef(TermRef(NoPrefix,object scala),object collection) scala.collection {class} object collection {class} true List({class})"),
        "TypeRef(NoPrefix,module class <root>) <root> module class <root> val <none> module class <root> false List(module class <root>)".to_owned(),
        "TermRef(TermRef(NoPrefix,object <root>),object scala) <root>.scala module class scala object scala module class scala true List(module class scala)".to_owned(),
        "true false true false".to_owned(),
        "true true false".to_owned(),
        format!("scala.collection.Seq Ident(\"collection\") object collection {class} TypeRef({scala},{class})"),
        "(5,5)".to_owned(),
        "3".to_owned(),
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), expected);
}

/// `Symbol.noSymbol` answers dotty's `<none>` for `fullName`, no flags, itself for
/// `moduleClass` and `primaryConstructor`, empty lists for its parameters, case fields, children
/// and methods (#841).
#[test]
fn no_symbol_answers_names_flags_and_members_as_dotty() {
    let lib = "package ns\nimport scala.quoted.*\nobject M:\n  inline def info(): String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    val n = Symbol.noSymbol\n    \
               val all = List(n.fullName, n.flags.show, n.moduleClass.isNoSymbol, n.primaryConstructor.isNoSymbol,\n      \
               n.paramSymss, n.caseFields, n.children, n.methodMembers, n.methodMember(\"x\"))\n    \
               Expr(all.mkString(\",\"))\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(ns.M.info())\n";
    if let Some(out) = macro_output("nosymbol", lib, use_) {
        assert_eq!(out, "<none>,,true,true,List(),List(),List(),List(),List()\n");
    }
}

/// `TypeRepr.termSymbol` follows proxies as dotty's (#842): through an alias, an abstract type's
/// bound, an applied alias's constructor (not reduced: `G[x.type]` with `type G[A] = A` has
/// none), an object's `this` and an opaque type's right-hand side inside its scope; none for an
/// alias of a class, a class's `this`, an opaque type outside its scope and an intersection.
#[test]
fn term_symbol_follows_aliases_bounds_and_this_as_dotty() {
    let lib = "package ts\nimport scala.quoted.*\nobject D:\n  val x: Int = 1\n  type Alias = Int\n  \
               type AX = x.type\n  type F[A] = x.type\n  type G[A] = A\n  trait T:\n    type B <: x.type\n  \
               class C\n  object Ops:\n    opaque type O = x.type\n    inline def inside(): String = ${ insideImpl }\n    \
               def insideImpl(using Quotes): Expr[String] =\n      import quotes.reflect.*\n      \
               Expr(TypeRepr.of[O].termSymbol.name)\nobject M:\n  inline def info(): String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               val d = Symbol.requiredModule(\"ts.D\").moduleClass\n    val x = TypeRepr.of[D.x.type]\n    \
               val all = List(d.typeMember(\"Alias\").typeRef, d.typeMember(\"AX\").typeRef,\n      \
               Symbol.requiredClass(\"ts.D.T\").typeMember(\"B\").typeRef, d.typeMember(\"F\").typeRef.appliedTo(TypeRepr.of[Int]),\n      \
               d.typeMember(\"G\").typeRef.appliedTo(x), This(d).tpe, This(Symbol.requiredClass(\"ts.D.C\")).tpe,\n      \
               TypeRepr.of[D.Ops.O], AndType(x, TypeRepr.of[Int]))\n    \
               Expr(all.map(_.termSymbol.name).mkString(\",\"))\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(ts.M.info() + \" \" + ts.D.Ops.inside())\n";
    if let Some(out) = macro_output("termsymbol", lib, use_) {
        assert_eq!(out, "<none>,x,x,x,<none>,D,<none>,<none>,<none> x\n");
    }
}

/// `typeCheckErrors` lists the error of a macro in an argument of a selected method as often as
/// dotty (#864): once if the macro stops, twice if its call is transparent or the macro goes on.
#[test]
fn type_check_errors_lists_errors_of_macros_in_arguments_as_often_as_dotty() {
    let lib = "import scala.quoted.*\n\
        object M:\n  \
          inline def stop: Int = ${ stopImpl }\n  \
          transparent inline def clear: Int = ${ stopImpl }\n  \
          def stopImpl(using Quotes): Expr[Int] = quotes.reflect.report.errorAndAbort(\"no\")\n  \
          inline def goOn: Int = ${ goOnImpl }\n  \
          def goOnImpl(using Quotes): Expr[Int] = { quotes.reflect.report.error(\"no\"); '{ 1 } }\n";
    let use_ = "import scala.compiletime.testing.typeCheckErrors\n\
        class Box { def and(x: Int): Box = this }\n\
        object I:\n  \
          inline def stop: Box = new Box().and(M.stop)\n  \
          inline def clear: Box = new Box().and(M.clear)\n  \
          inline def goOn: Box = new Box().and(M.goOn)\n\
        object U:\n  \
          def main(args: Array[String]): Unit =\n    \
            println(typeCheckErrors(\"I.stop\").map(_.message))\n    \
            println(typeCheckErrors(\"I.clear\").map(_.message))\n    \
            println(typeCheckErrors(\"I.goOn\").map(_.message))\n";
    if let Some(out) = macro_output("argumenterrors", lib, use_) {
        assert_eq!(out, "List(no)\nList(no, no)\nList(no, no)\n");
    }
}

/// An operation on expanded inline calls that is constant is folded before code generation, as by
/// dotty's `FirstTransform`: a condition on it leaves one branch (#1442).
#[test]
fn operations_on_constant_inline_calls_leave_no_code() {
    let code = "object I { inline def two(x: Int): Int = x + x }\n\
        object U {\n  \
          def branch: String = if I.two(1) == 2 then \"taken\" else \"dropped\"\n  \
          def negated: String = if -I.two(1) < 0 then \"taken\" else \"dropped\"\n  \
          def check(): Unit = assert(I.two(1) + 1 == 3)\n\
        }\n";
    let sources = written("foldedinlinecalls-src", &[("U.scala", code)]);
    let (out, compiled) = compile("foldedinlinecalls", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("U$.class")).expect("the class file of object U");
    let mentions = |text: &[u8]| class.windows(text.len()).any(|w| w == text);
    assert!(mentions(b"taken") && !mentions(b"dropped") && !mentions(b"assertFailed"));
}

/// Compiles macro library `lib`, then `use_` against it, and runs its `object U` on the JVM: its
/// output, or `None` without java.
fn macro_output(name: &str, lib: &str, use_: &str) -> Option<String> {
    let sources = written(&format!("{name}-src"), &[("M.scala", lib), ("U.scala", use_)]);
    let (lib_out, compiled) = compile(&format!("{name}-lib"), &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.arg("--cp").arg(&lib_out);
    let (out, compiled) = compile_against(name, &sources[1..], command);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib_out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "U"]).output();
    Some(String::from_utf8_lossy(&run.expect("running java").stdout).into_owned())
}

/// Type variables in contravariant positions of a quote pattern read from TASTy are approximated
/// from above, as `in` of zio's `'{ $layer: ZLayer[in, e, out] }` (#1103).
#[test]
fn contravariant_type_variables_of_patterns_are_bound_from_above() {
    let lib = "import scala.quoted.*\ntrait Layer[-In, +E, +Out]\ntrait Con[-A]\ntrait Ctx\n\
               trait Trc\nobject M:\n  inline def types(inline l: Any): String = ${ impl('l) }\n  \
               def impl(l: Expr[Any])(using Quotes): Expr[String] =\n    \
               def show[T: Type]: String = Type.show[T]\n    Expr(l match\n      \
               case '{ $l: Layer[in, e, out] } => List(show[in], show[e], show[out]).mkString(\" \")\n      \
               case '{ $c: Con[Con[List[a]]] } => \"nested \" + show[a]\n      \
               case '{ $f: Function1[a, Con[b]] } => s\"function ${show[a]} ${show[b]}\")\n  \
               inline def of[T]: String = ${ ofImpl[T] }\n  \
               def ofImpl[T: Type](using Quotes): Expr[String] = Expr(Type.of[T] match\n      \
               case '[Con[a]] => Type.show[a])\n";
    let use_ = "object U:\n  val nested: Con[Con[List[Ctx]]] = new Con[Con[List[Ctx]]] {}\n  \
                val f: String => Con[Ctx] = _ => new Con[Ctx] {}\n  \
                def layer(b: Boolean = false): Layer[Ctx, Nothing, Trc & Ctx] = null\n  \
                def main(args: Array[String]): Unit =\n    println(M.types(layer()))\n    \
                println(M.types(nested))\n    println(M.types(f))\n    println(M.of[Con[Ctx]])\n";
    if let Some(out) = macro_output("contravariantvars", lib, use_) {
        let expected = "Ctx scala.Nothing Trc & Ctx\nnested Ctx\nfunction java.lang.String Ctx\nCtx\n";
        assert_eq!(out, expected);
    }
}

/// Type variables of quote patterns are approximated by the variances of the type constructor as
/// written: of an alias, its own, not those of the class it stands for (#1103).
#[test]
fn type_variables_of_patterns_take_the_variance_of_an_alias() {
    let lib =
        std::fs::read_to_string(root().join("tests/macros/PatternVariances.scala")).expect("the macros");
    let calls = [
        (
            "types(new X)",
            "flip scala.Int java.lang.String\nsame java.lang.String scala.Int\none java.lang.String\ndeclared scala.Int java.lang.String\ntwice java.lang.String scala.Int\nagain scala.Int java.lang.String",
        ),
        ("of[Layer[String, Int]]", "flip scala.Int java.lang.String"),
        ("of[Con[Layer[String, Int]]]", "nested one java.lang.String"),
        ("of[Con[Layer[String, Long]]]", "nested flip scala.Long java.lang.String"),
        ("of[Con[Con[String]]]", "matched java.lang.String"),
        ("of[Opaques.Sink[String]]", "none"),
        ("of[Opaques.Plain[String]]", "none"),
        ("of[abs.F[String]]", "none"),
        ("of[abs.G[String]]", "none"),
        ("in[Con, Con[String]]", "in java.lang.String"),
        ("invariant[Con, Con[String]]", "invariant scala.Nothing"),
    ];
    let printed: String = calls.iter().map(|(call, _)| format!("    println(M.{call})\n")).collect();
    let use_ = format!(
        "object U:\n  class X extends Layer[String, Int]\n  def main(args: Array[String]): Unit =\n{printed}"
    );
    if let Some(out) = macro_output("patternvariances", &lib, &use_) {
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            calls.iter().flat_map(|(_, e)| e.lines()).collect::<Vec<_>>()
        );
    }
}

/// A macro body calls the overload without `@targetName` where another of the same erased
/// signature has one, as izumi-reflect's `extractVariance` (#1103).
#[test]
fn macro_bodies_tell_overloads_apart_by_their_target_names() {
    let lib = "import scala.annotation.targetName\nimport scala.quoted.*\ntrait Api:\n  type Sym\n  \
               type Flag\n  def sym: Sym\n  def flag: Flag\nabstract class Picker(val api: Api):\n  \
               import api.*\n  private def pick(s: Sym): String = \"symbol, \" + pick(flag)\n  \
               @targetName(\"pickFlag\")\n  private def pick(f: Flag): String = s\"flag $f\"\n  \
               def both: String = pick(sym)\nobject Strings extends Api:\n  type Sym = String\n  \
               type Flag = Int\n  def sym: Sym = \"s\"\n  def flag: Flag = 3\nobject M:\n  \
               inline def picked: String = ${ impl }\n  \
               def impl(using Quotes): Expr[String] = Expr(new Picker(Strings) {}.both)\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(M.picked)\n";
    if let Some(out) = macro_output("targetnames", lib, use_) {
        assert_eq!(out, "symbol, flag 3\n");
    }
}

/// A macro body calls the inherited overload where one of a subclass has the same erased
/// parameters as declared, but others as seen from the object (#1103).
#[test]
fn macro_bodies_tell_inherited_overloads_apart_as_seen_from_their_prefix() {
    let lib = "import scala.quoted.*\ntrait Base { def f(o: Object): Int = 7 }\n\
               trait Generic[A] extends Base { def f(x: A): String = s\"generic $x\" }\n\
               object Strings extends Generic[String]\nobject M:\n  \
               inline def called: String = ${ impl }\n  def impl(using Quotes): Expr[String] =\n    \
               import Strings.f\n    Expr(s\"${f(List(1))} ${f(x = \"a\")}\")\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(M.called)\n";
    if let Some(out) = macro_output("inheritedoverloads", lib, use_) {
        assert_eq!(out, "7 generic a\n");
    }
}

/// A macro body runs that selects a member only a refinement declares, cast to the member's
/// singleton type on the refined type, as izumi-reflect's `ReflectionUtil._ctx` (#1103).
#[test]
fn members_only_a_refinement_declares_are_read_in_macro_bodies() {
    let lib = "import scala.quoted.*\nobject Hidden:\n  opaque type Context = Any\n\
               final class Fields(value: Any) extends Selectable:\n  \
               def selectDynamic(name: String): Any = s\"$name of $value\"\nobject M:\n  \
               inline def context: String = ${ impl }\n  def context(of: Any): Hidden.Context =\n    \
               new Fields(of).asInstanceOf[Fields { def ctx: Hidden.Context }].ctx\n  \
               def impl(using Quotes): Expr[String] = Expr(context(\"quotes\").toString)\n";
    let use_ = "object U:\n  def main(args: Array[String]): Unit = println(M.context)\n";
    if let Some(out) = macro_output("refinedmember", lib, use_) {
        assert_eq!(out, "ctx of quotes\n");
    }
}

/// Compiles `object Main` printing `expr` against library `jar` of tests/macros/lib, whose inline
/// bodies are read from TASTy, and runs it on the JVM; its output, or `None` without java.
fn run_inlined(jar: &str, name: &str, expr: &str) -> Option<String> {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return None;
    }
    let dir = root().join("tmp/jvm-test").join(name).join(std::process::id().to_string());
    let (source, out) = (dir.join("Main.scala"), dir.join("out"));
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let code = format!("object Main:\n  def main(args: Array[String]) = println({expr})\n");
    std::fs::write(&source, code).expect("writing");
    let jar = root().join("tests/macros/lib").join(jar);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", dir.join("cache")).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source);
    let compiled = cmd.output().expect("scivolo-jvm");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let _ = std::fs::remove_dir_all(&dir);
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// `macrolib.Inlined.writer` makes an anonymous class implementing the polymorphic
/// `writeToObject[R]` of a generic trait: the class gets its bridge, as dotty's (#525).
#[test]
fn an_inlined_anonymous_class_bridges_a_polymorphic_method() {
    let out = run_inlined("macros-jvm.jar", "inlined-bridge", "macrolib.Inlined.writer[String].run(\"a\")");
    assert!(out.as_deref().is_none_or(|o| o == "wrote a\n"), "{out:?}");
}

/// `macrolib.Inlined.projection` casts to the type projection `Writers#ObjectWriter[Int]`: 1, as
/// dotty's.
#[test]
fn an_inlined_type_projection_is_read() {
    let out = run_inlined(
        "macros-jvm.jar",
        "inlined-projection",
        "macrolib.Inlined.projection(macrolib.Inlined.writer[Int])",
    );
    assert!(out.as_deref().is_none_or(|o| o == "1\n"), "{out:?}");
}

/// `macrolib.Inlined.iarray` calls the constructor of `Node(subs: IArray[Node.Sub])`, whose
/// signature names the nested class `macrolib.Node$.Sub[]`: 1, as dotty's.
#[test]
fn an_inlined_constructor_of_an_iarray_parameter_is_found() {
    let out = run_inlined("macros-jvm.jar", "inlined-iarray", "macrolib.Inlined.iarray");
    assert!(out.as_deref().is_none_or(|o| o == "1\n"), "{out:?}");
}

/// `macrolib.Inlined.named` calls the overload of `Leaf.variance` with `@targetName`, whose
/// selection in TASTy is target-signed: `name`, as dotty's.
#[test]
fn an_inlined_selection_of_a_target_named_overload_is_found() {
    let out = run_inlined("macros-jvm.jar", "inlined-target", "macrolib.Inlined.named");
    assert!(out.as_deref().is_none_or(|o| o == "name\n"), "{out:?}");
}

/// `macrolib.Inlined.wildcard` selects `parts` of a lambda parameter typed `leaves.A`, `leaves` an
/// `Iterator[? <: Leaf]`: 2, as dotty's.
#[test]
fn an_inlined_member_of_a_wildcard_element_is_found() {
    let expr = "macrolib.Inlined.wildcard(Iterator(new macrolib.Leaf))";
    let out = run_inlined("macros-jvm.jar", "inlined-wildcard", expr);
    assert!(out.as_deref().is_none_or(|o| o == "2\n"), "{out:?}");
}

/// `macrolib.Described.union` needs `IsUnion[A]`, whose transparent inline given's macro aborts for a
/// type that is no union: the search for `Described[Int]` takes `fallback`, as dotty's (#535).
#[test]
fn an_aborted_transparent_given_fails_its_candidate() {
    let expr = "summon[macrolib.Described[Int]].show + \" \" + summon[macrolib.Described[Int | String]].show";
    let out = run_inlined("macros-jvm.jar", "aborted-given", expr);
    assert!(out.as_deref().is_none_or(|o| o == "fallback union\n"), "{out:?}");
}

/// Macros in the code of `typeChecks` whose type arguments are inferred, `describe(1)` and
/// `elemOf(List(1))`, expand with those instantiated: `true`, as dotty's.
#[test]
fn a_macro_in_type_checked_code_sees_its_inferred_type_arguments() {
    let code = "macrolib.Macros.describe(1).length + macrolib.Macros.elemOf(List(1)).length";
    let expr = format!("scala.compiletime.testing.typeChecks(\"{code}\")");
    let out = run_inlined("macros-jvm.jar", "checked-macro-targs", &expr);
    assert!(out.as_deref().is_none_or(|o| o == "true\n"), "{out:?}");
}

/// `macrolib.Overridden.owners[RunC]` lists the owners of the members `RunC.run` overrides by
/// `Symbol.allOverriddenSymbols`: `RunB,RunA`, as dotty's.
#[test]
fn a_macro_lists_the_overridden_symbols() {
    let out = run_inlined("macros-jvm.jar", "all-overridden", "macrolib.Overridden.owners[macrolib.RunC]");
    assert!(out.as_deref().is_none_or(|o| o == "RunB,RunA\n"), "{out:?}");
}

/// `macrolib.Universal.annotationCount` counts the annotations of `Object` and `Any`: 0, as dotty's.
#[test]
fn a_macro_reads_the_annotations_of_object() {
    let out = run_inlined("macros-jvm.jar", "object-annotations", "macrolib.Universal.annotationCount");
    assert!(out.as_deref().is_none_or(|o| o == "0\n"), "{out:?}");
}

/// `macrolib.Inlined.heads` matches `erasedValue[(T, U)]` against `_: (h1 *: t1, h2 *: t2)`, a
/// type pattern binding variables below its top: `two heads`, as dotty's.
#[test]
fn an_inlined_nested_type_pattern_is_read() {
    let expr = "macrolib.Inlined.heads[(Int, String), (Long, Int)]";
    let out = run_inlined("macros-jvm.jar", "inlined-heads", expr);
    assert!(out.as_deref().is_none_or(|o| o == "two heads\n"), "{out:?}");
}

/// The inline implicit `maker` that package object `macrolib.pkgauto` inherits, found through an
/// import of the package, runs with the package object as its trait's `this`: `named x`, as
/// dotty's (#540).
#[test]
fn an_inline_implicit_of_a_package_object_runs_on_the_object() {
    let expr = "{ import macrolib.pkgauto.*; summon[macrolib.Maker].make() }";
    let out = run_inlined("macros-jvm.jar", "package-object-this", expr);
    assert!(out.as_deref().is_none_or(|o| o == "named x\n"), "{out:?}");
}

/// `legacy331.Patterns.probe` of tests/macros/lib/legacy331.jar, built by Scala 3.3.1, matches the
/// infix quote pattern `'[t *: ts]`, whose type variables Scala 3.3.1 lists in another order than
/// the shape defines them: dotty's output (#529).
#[test]
fn a_scala_3_3_1_infix_quote_pattern_matches() {
    let out = run_inlined("legacy331.jar", "legacy331-infix", "legacy331.Patterns.probe[(String, Double)]");
    let expected = "infix java.lang.String / scala.*:[scala.Double, scala.Tuple$package.EmptyTuple]; \
                    list scala.Tuple2[scala.Predef.String, scala.Double]; either scala.Int\n";
    assert!(out.as_deref().is_none_or(|o| o == expected), "{out:?}");
}

/// The calls of constructors with using clauses in tests/macros/lib/legacy31.jar, built by Scala
/// 3.1.3, have a leading `()` that Scala 3.2 no longer pickles: `new Only()(using env)`, as in
/// verify 1.0.0's `RecorderMacro`. Macro implementations and inline methods with them expand as
/// dotty's (#1307).
#[test]
fn constructor_calls_of_scala_3_1_with_using_clauses_are_read() {
    let expr = "{ given legacy31.Env = new legacy31.Env(4); given String = \"t\"; \
                legacy31.Calls.recorded(1 + 1) + \"; \" + legacy31.Calls.inlined }";
    let out = run_inlined("legacy31.jar", "legacy31-using", expr);
    assert!(out.as_deref().is_none_or(|o| o == "2; 1 1 1 3 1 1 7s; 4 t 3 7\n"), "{out:?}");
}

/// A type variable in a contravariant position of a quote pattern read from the TASTy of Scala
/// 3.3.1 is approximated from above (#1103).
#[test]
fn a_scala_3_3_1_contravariant_type_variable_is_bound_from_above() {
    let expr = "legacy331.Variances.types(new legacy331.Layer[String, Nothing, Int] {})";
    let out = run_inlined("legacy331.jar", "legacy331-variances", expr);
    assert!(out.as_deref().is_none_or(|o| o == "java.lang.String scala.Nothing scala.Int\n"), "{out:?}");
}

/// A macro body dotty compiled refers to a method through a path that gives its parameters other
/// types than it declares, as izumi-reflect's to `ArraySeq.evidenceIterableFactory` (#1103).
#[test]
fn macro_bodies_refer_to_methods_signed_as_seen_from_their_prefix() {
    let out = run_inlined("legacy331.jar", "legacy331-signatures", "legacy331.Signatures.shown");
    assert!(out.as_deref().is_none_or(|o| o == "int 1\n"), "{out:?}");
}

#[test]
fn a_macro_call_runs_from_tasty() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/from-tasty").join(std::process::id().to_string());
    let (jar, source, out) = (dir.join("macros-jvm.jar"), dir.join("FromTasty.scala"), dir.join("out"));
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test/from-tasty");
    std::fs::copy(root().join("tests/macros/lib/macros-jvm.jar"), &jar).expect("copying the jar");
    let code = "object FromTasty:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let cache = dir.join("cache");
    let compile = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        cmd.env("SCIVOLO_CACHE", &cache).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source);
        let compiled = cmd.output().expect("running scivolo-jvm");
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    };
    let entries = || -> Vec<PathBuf> {
        let listed = std::fs::read_dir(cache.join("tasty-nir")).map(|d| d.flatten().map(|e| e.path()));
        listed.map(|d| d.filter(|p| p.join(lower::CACHE_SOURCE).exists()).collect()).unwrap_or_default()
    };
    let marker =
        |entry: &Path| std::fs::metadata(entry.join("macrolib/Macros.lowered")).and_then(|m| m.modified());

    compile();
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "FromTasty"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
    let first = entries();
    assert_eq!(first.len(), 1, "{first:?}");
    let lowered = marker(&first[0]).expect("a lowered TASTy file");

    compile();
    assert_eq!((entries(), marker(&first[0]).ok()), (first.clone(), Some(lowered)));

    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(&jar).and_then(|f| f.set_modified(later)).expect("touching");
    compile();
    assert_eq!(entries().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_call_runs_from_the_tasty_of_a_class_directory() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/from-tasty-dir").join(std::process::id().to_string());
    let (classes, source, out) = (dir.join("classes"), dir.join("FromDir.scala"), dir.join("out"));
    let jar = std::fs::File::open(root().join("tests/macros/lib/macros-jvm.jar")).expect("the jar");
    zip::ZipArchive::new(jar).and_then(|mut z| z.extract(&classes)).expect("extracting the jar");
    let code = "object FromDir:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let cache = dir.join("cache");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", &cache).arg("--cp").arg(&classes).arg("-d").arg(&out).arg(&source);
    let compiled = cmd.output().expect("running scivolo-jvm");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), classes.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "FromDir"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "6\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A class of the VM's quotes implementation on the classpath, as with scala3-compiler there,
/// leaves macro calls to the VM's own.
#[test]
fn a_macro_call_runs_with_a_quotes_impl_on_the_classpath() {
    let dir = root().join("tmp/jvm-test/quotes-impl").join(std::process::id().to_string());
    let (classes, out) = (dir.join("classes"), dir.join("out"));
    let jar = std::fs::File::open(root().join("tests/macros/lib/macros-jvm.jar")).expect("the jar");
    zip::ZipArchive::new(jar).and_then(|mut z| z.extract(&classes)).expect("extracting the jar");
    let (impl_source, source) = (dir.join("QuotesImpl.scala"), dir.join("WithImpl.scala"));
    std::fs::write(&impl_source, "package scala.quoted.runtime.impl\n\nclass QuotesImpl\n").expect("writing");
    let code = "object WithImpl:\n  def main(args: Array[String]) = println(macrolib.Macros.twice(3))\n";
    std::fs::write(&source, code).expect("writing");
    let compile = |cp: &[&Path], to: &Path, file: &Path| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        cp.iter().for_each(|p| _ = cmd.arg("--cp").arg(p));
        cmd.env("SCIVOLO_CACHE", dir.join("cache")).arg("-d").arg(to).arg(file);
        let compiled = cmd.output().expect("running scivolo-jvm");
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    };

    compile(&[], &classes, &impl_source);
    compile(&[&classes], &out, &source);
    assert!(out.join("WithImpl.class").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Compiles `code` as tmp/jvm-test/from-tasty-33/`name`.scala with only the macro library built
/// by Scala 3.3.3 (`tests/macros/lib/Legacy33.scala`) on the classpath, in a cache of its own.
fn compile_over_legacy(name: &str, code: &str) -> (PathBuf, PathBuf, Output) {
    compile_over_legacy_with(name, code, &[])
}

/// Compiles as `compile_over_legacy` does, finding no JDK.
fn compile_over_legacy_without_jdk(name: &str, code: &str) -> (PathBuf, PathBuf, Output) {
    compile_over_legacy_with(name, code, &[("JAVA_HOME", ""), ("PATH", "")])
}

fn compile_over_legacy_with(name: &str, code: &str, env: &[(&str, &str)]) -> (PathBuf, PathBuf, Output) {
    let dir = root().join("tmp/jvm-test/from-tasty-33").join(format!("{name}-{}", std::process::id()));
    let (source, out) = (dir.join(format!("{name}.scala")), dir.join("out"));
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test/from-tasty-33");
    std::fs::write(&source, code).expect("writing");
    let jar = root().join("tests/macros/lib/legacy33.jar");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let never_built = dir.join("never-built-classes");
    cmd.envs(env.iter().copied()).env("SCIVOLO_CACHE", dir.join("cache"));
    cmd.args(["--cp".as_ref(), jar.as_os_str()]);
    cmd.args(["--cp".as_ref(), never_built.as_os_str()]).arg("-d").arg(&out).arg(&source);
    (dir, out, cmd.output().expect("running scivolo-jvm"))
}

#[test]
fn macros_built_by_scala_3_3_run_from_tasty() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "case class P(a: Int, b: String)\n\
                case class Q(n: Int)\n\
                object Q:\n  given Conversion[Q, Q] = q => q\n\
                object Legacy33:\n  def main(args: Array[String]): Unit =\n\
                \x20   println(legacy.Legacy.kind[List[Int]])\n\
                \x20   println(legacy.Legacy.kind[String])\n\
                \x20   println(legacy.Legacy.fields[P])\n\
                \x20   println(legacy.Legacy.members[P])\n\
                \x20   println(legacy.Legacy.converted[Q])\n\
                \x20   println(legacy.Legacy.preferred[String])\n\
                \x20   println(legacy.Functions.parameter((x: Int) => x))\n\
                \x20   println(legacy.Legacy.escaping[String])\n\
                \x20   println(legacy.Legacy.optional[Option[Int]])\n\
                \x20   println(legacy.Legacy.optional[String])\n\
                \x20   println(legacy.Legacy.joint)\n\
                \x20   println(summon[legacy.Located].line)\n\
                \x20   println(legacy.Legacy.spliced)\n\
                \x20   println(legacy.Legacy.fromScalaFile)\n\
                \x20   println(legacy.Legacy.bundled)\n\
                \x20   println(legacy.Legacy.marked)\n\
                \x20   println(legacy.Legacy.counted)\n\
                \x20   println(legacy.Legacy.greeted)\n\
                \x20   println(legacy.Legacy.spanned)\n\
                \x20   println(legacy.Legacy.canonical)\n\
                \x20   println(legacy.Legacy.usings[String])\n";
    let (dir, out, compiled) = compile_over_legacy("Legacy33", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (jar, library) =
        (root().join("tests/macros/lib/legacy33.jar"), root().join("ref/libs/scala-library-3.9.0.jar"));
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Legacy33"]).output();
    let expected = "list of scala.Int\nother java.lang.String\n2\nP P 1\nto Q\n\
                    scala.collection.immutable.List[scala.Predef.String]\n\
                    scala.Int\n\
                    0:scala.Predef.String,1:scala.Int\noption of scala.Int\nplain\n3\n42\n\
                    spliced!\ntrue\nhello from a bundle\ntrue\n7\nhi java\n5 ms\nscala.Some scala.None$\n19\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Scala 3.3 pickles `legacy.Legacy.usingsImpl[T: Type](using Quotes)` with one clause, the
/// implicit evidence first: an implicit clause, as dotty reads it; arguments without `using` get
/// dotty's error.
#[test]
fn a_scala_3_3_mixed_clause_is_implicit_as_its_first_parameter() {
    let code = "object Mixed:\n  def main(args: Array[String]): Unit = \
                println(legacy.Legacy.usingsImpl[Int](???, ???))\n";
    let (dir, _, compiled) = compile_over_legacy("Mixed", code);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains("Context bounds will map to context parameters."), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_implementation_read_from_tasty_is_refused_by_name() {
    let refused = |name: &str, call: &str, message: &str| {
        let code = format!(
            "object {name}:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.{call})\n"
        );
        let (dir, _, compiled) = compile_over_legacy(name, &code);
        assert!(!compiled.status.success());
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(stderr.contains(message), "{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    };
    let file = "a macro implementation read from TASTy: reading TASTy does not support signature \
                polymorphic call read from TASTy (legacy.Refused)";
    refused("RefusedFile", "refusedFile", file);
    let caught = "a macro implementation the VM cannot run: signature polymorphic call read from \
                  TASTy (legacy.Unread$.size)";
    refused("CaughtStub", "caught", caught);
    let defaulted = "a Java member with code (legacy.Defaulted.name) (legacy.Defaulted)";
    refused("JavaDefault", "defaulted", defaulted);
    refused(
        "JavaClass",
        "counted3",
        "a macro implementation read from TASTy: a Java class with code (legacy.Counted)",
    );
    refused(
        "JavaGeneric",
        "mapped",
        "a macro implementation read from TASTy: a generic Java interface (legacy.Mapper)",
    );
}

/// Members naming JDK classes javalib lacks are declared by the JDK: expected from dotty 3.9.0.
#[test]
fn members_whose_signatures_name_jdk_classes_javalib_lacks_run() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Jdk:\n  def main(args: Array[String]): Unit =\n    \
                println((legacy.Sealing.size, legacy.Sealing.made, legacy.Sealing.keyed))\n";
    let (dir, out, compiled) = compile_over_legacy("Jdk", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Jdk"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "(3,null,1)\n");
    let _ = std::fs::remove_dir_all(&dir);

    let code = "object Thrown:\n  def main(args: Array[String]): Unit = println(legacy.Sealing.blockSize)\n";
    let (dir, _, compiled) = compile_over_legacy("Thrown", code);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let thrown = "java.lang.NullPointerException:    legacy.CipherOps.blockSize(Sealing.scala:6)";
    assert!(!compiled.status.success() && stderr.contains(thrown), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `legacy.CipherOps.blockSize` names `javax.crypto.Cipher`, which is missing without a JDK: a
/// macro that builds a `legacy.Sealed`, a `CipherOps`, runs; one that calls the member is refused
/// by its name.
#[test]
fn a_member_whose_signature_names_a_missing_class_is_left_out() {
    let code = "object Sealed:\n  def main(args: Array[String]): Unit = println(legacy.Sealing.size)\n";
    let (dir, _, compiled) = compile_over_legacy_without_jdk("Sealed", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let _ = std::fs::remove_dir_all(&dir);

    let code =
        "object Unsealed:\n  def main(args: Array[String]): Unit = println(legacy.Sealing.blockSize)\n";
    let (dir, _, compiled) = compile_over_legacy_without_jdk("Unsealed", code);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let refusal = "a macro implementation the VM cannot run: a member whose signature names a missing \
                   class legacy.CipherOps.blockSize (legacy.Sealing$.blockSizeImpl)";
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `legacy.Maker.make` overrides `Plain.make` with a result missing without a JDK,
/// `legacy.Keyed.random` is initialized with its class: leaving either out would give `plain` and `0` where dotty
/// gives `null` and `1`, so their files are refused.
#[test]
fn a_member_whose_leaving_out_changes_the_code_refuses_its_file() {
    for (name, call, top) in [("Made", "made", "legacy.Maker"), ("Keyed", "keyed", "legacy.Keyed")] {
        let code = format!(
            "object {name}:\n  def main(args: Array[String]): Unit = println(legacy.Sealing.{call})\n"
        );
        let (dir, _, compiled) = compile_over_legacy_without_jdk(name, &code);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        let refusal =
            format!("reading TASTy does not support selection of an unknown member read from TASTy ({top})");
        assert!(!compiled.status.success() && stderr.contains(&refusal), "{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_macro_call_in_a_macro_implementation_read_from_tasty_runs_before_it() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Nested:\n  def main(args: Array[String]): Unit =\n\
                \x20   println(legacy.Legacy.reached)\n\
                \x20   println(legacy.Legacy.held)\n\
                \x20   println(legacy.Legacy.measured)\n";
    let (dir, out, compiled) = compile_over_legacy("Nested", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (jar, library) =
        (root().join("tests/macros/lib/legacy33.jar"), root().join("ref/libs/scala-library-3.9.0.jar"));
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Nested"]).output();
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), "104\n40\n3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `legacy.Legacy.failed` accesses two modules whose initializer throws, a `RuntimeException`
/// and an `AssertionError`, each twice: as dotty's JVM, once and in a later expansion.
#[test]
fn a_module_whose_initializer_threw_in_a_macro_fails_as_a_jvm_class() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Failed:\n  def main(args: Array[String]): Unit =\n\
                \x20   println(legacy.Legacy.failed)\n\
                \x20   println(legacy.Legacy.failed)\n";
    let (dir, out, compiled) = compile_over_legacy("Failed", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (jar, library) =
        (root().join("tests/macros/lib/legacy33.jar"), root().join("ref/libs/scala-library-3.9.0.jar"));
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Failed"]).output();
    let expected = "java.lang.ExceptionInInitializerError java.lang.NoClassDefFoundError \
                    java.lang.AssertionError java.lang.NoClassDefFoundError\n\
                    java.lang.NoClassDefFoundError java.lang.NoClassDefFoundError \
                    java.lang.NoClassDefFoundError java.lang.NoClassDefFoundError\n";
    assert_eq!(String::from_utf8_lossy(&run.expect("running java").stdout), expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `legacy.Legacy.stubbed` reaches a deferred file whose inner macro call fails module
/// `legacy.Stubbed` on a stub, then catches its own access of that module: refused.
#[test]
fn a_module_whose_initializer_was_refused_in_a_macro_refuses_each_access() {
    let code = "object Stubbed:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.stubbed)\n";
    let (dir, _, compiled) = compile_over_legacy("Stubbed", code);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && stderr.contains("(legacy.Sized$.size)"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_call_read_from_tasty_searches_implicits_in_its_source_context() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object Searched:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.contexts)\n";
    let (dir, out, compiled) = compile_over_legacy("Searched", code);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (jar, library) =
        (root().join("tests/macros/lib/legacy33.jar"), root().join("ref/libs/scala-library-3.9.0.jar"));
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Searched"]).output();
    assert_eq!(
        String::from_utf8_lossy(&run.expect("running java").stdout),
        "5,7,7,-1,3,10,7,-1,92 scala.collection.immutable.List[scala.Int]\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_refused_macro_expansion_names_its_reason_in_the_file_it_refuses() {
    let code = "object InFile:\n  def main(args: Array[String]): Unit = println(legacy.Legacy.refusedFile)\n";
    let (dir, _, _) = compile_over_legacy("InFile", code);
    let other = dir.join("Other.scala");
    std::fs::write(&other, "object Other:\n  val x = 1\n").expect("writing");
    let again = dir.join("Again.scala");
    std::fs::write(&again, "object Again:\n  val y = legacy.Legacy.refusedFile\n").expect("writing");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.env("SCIVOLO_CACHE", dir.join("cache")).arg("--cp").arg(root().join("tests/macros/lib/legacy33.jar"));
    cmd.arg("-d").arg(dir.join("out")).arg(dir.join("InFile.scala")).arg(&other).arg(&again);
    let compiled = cmd.output().expect("running scivolo-jvm");

    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!compiled.status.success());
    for file in ["InFile", "Again"] {
        let reason =
            format!("{file}.scala: the typer does not support a macro implementation read from TASTy");
        assert!(stderr.contains(&reason), "{stderr}");
    }
}

/// A string literal over 65,535 bytes of modified UTF-8, as a value or as a case of a string
/// match, gets dotty's error at the literal; one of 65,535 bytes compiles.
#[test]
fn string_constants_over_65535_bytes_are_errors_at_the_literal() {
    let long = "€".repeat(21_846);
    let code = format!(
        "object LongStr {{\n  val s = \"{long}\"\n  def m(x: String) = x match\n    case \"{long}\" => 1\n    \
         case _ => 0\n}}\n"
    );
    let source = root().join("tmp/jvm-test/LongStr.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    std::fs::write(&source, code).expect("writing");
    let (_, compiled) = compile("longstr", &source);
    assert!(!compiled.status.success());
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    for at in ["2:10", "4:9"] {
        let error = format!("LongStr.scala:{at}: String constant is too long for the JVM");
        assert!(stderr.contains(&error), "{stderr}");
    }

    let fits = format!("object FitStr {{\n  val s = \"{}\"\n}}\n", "€".repeat(21_845));
    let source = root().join("tmp/jvm-test/FitStr.scala");
    std::fs::write(&source, fits).expect("writing");
    let (_, compiled) = compile("fitstr", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

/// Compiles `code` as tmp/jvm-test/`name`.scala and expects a refusal containing `message`.
fn refuses(name: &str, code: &str, message: &str) {
    let source = root().join(format!("tmp/jvm-test/{name}.scala"));
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    std::fs::write(&source, code).expect("writing");
    let (_, compiled) = compile(name, &source);
    assert!(!compiled.status.success());
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains(message), "{stderr}");
}

/// A `@tailrec` method of a value class calling itself on another value but not last is refused.
#[test]
fn calls_through_a_value_class_outside_tail_position_are_errors() {
    let code = "class Cell(val tail: Cell)\nimplicit class Cells(val self: Cell) extends AnyVal {\n  \
                @annotation.tailrec\n  def count: Int = if self == null then 0 else 1 + self.tail.count\n}\n";
    refuses("valuetailrec", code, "Cannot rewrite recursive call: it is not in tail position");
}

/// A method's generic signature mentions a recursive match alias whose expansions grow.
#[test]
fn signatures_expand_a_recursive_match_alias_once() {
    let code = "import scala.compiletime.ops.int.*\n\
                type Loop[N <: Int, Acc <: Tuple] <: Tuple = N match\n  case 0 => Acc\n  \
                case _ => Loop[N - 1, Int *: Acc]\nclass Box[P]\nobject Test:\n  \
                def make[N <: Int](n: N): Box[Loop[N, EmptyTuple]] = new Box\n  val b = make(3)\n";
    let source = root().join("tmp/jvm-test/recursivematchalias.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    std::fs::write(&source, code).expect("writing");
    let (_, compiled) = compile("recursivematchalias", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

#[test]
fn a_jdk_method_s_signature_erases_a_type_parameter_to_its_bound() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let source = root().join("tmp/jvm-test/boundsig.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "object Boundsig { def d = classOf[String].getAnnotation(classOf[Deprecated]) }";
    std::fs::write(&source, code).expect("writing");
    let (out, compiled) = compile("boundsig", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let tasty = std::fs::read(out.join("Boundsig.tasty")).expect("Boundsig.tasty");
    assert!(tasty.windows(b"Annotation".len()).any(|w| w == b"Annotation"), "a signature of `Annotation`");
}

/// Writes `files`, each a name and its code, into tmp/jvm-test/`name`.
fn written(name: &str, files: &[(&str, &str)]) -> Vec<PathBuf> {
    let dir = root().join("tmp/jvm-test").join(name);
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let write = |&(file, code): &(&str, &str)| {
        let path = dir.join(file);
        std::fs::write(&path, code).expect("writing");
        path
    };
    files.iter().map(write).collect()
}

#[test]
fn an_annotated_type_other_files_give_too_pickles_as_alone() {
    let sources = written(
        "annotatedunit",
        &[
            (
                "a.scala",
                "class tag extends scala.annotation.StaticAnnotation\ntrait A { def f: Int @tag = 1; def h = f }\n",
            ),
            ("b.scala", "trait B { def g: Int @tag = 2; def a: A; def other = a.f }\n"),
        ],
    );
    let (unit, compiled) = compile_all("annotatedunit-unit", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let (alone, compiled) = compile("annotatedunit-alone", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for name in ["A.tasty", "A.class", "tag.tasty"] {
        let bytes = |out: &Path| std::fs::read(out.join(name)).expect("an output file");
        assert!(bytes(&unit) == bytes(&alone), "{name} differs");
    }
}

#[test]
fn a_use_of_a_well_known_class_the_unit_removes_is_refused() {
    let code = "package scala { object Unit }\npackage p { class U { def t = () } }\n";
    refuses("unitremoved", code, "a reference to a library symbol a definition of the unit replaces");
}

#[test]
fn a_definition_of_scala_unit_is_the_well_known_unit() {
    let source = root().join("tmp/jvm-test/unitdefined.scala");
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    let code = "package scala { final abstract class Unit private extends AnyVal }\n\
                package p { class U { def t = summon[scala.reflect.ClassTag[Unit]] } }\n";
    std::fs::write(&source, code).expect("writing");
    let (out, compiled) = compile("unitdefined", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let u = std::fs::read(out.join("p/U.class")).expect("p/U.class");
    assert!(u.windows(12).any(|w| w == b"UnitManifest"), "ClassTag.Unit not referred to");
}

#[test]
fn any_val_of_a_unit_of_several_files_is_the_well_known_any_val() {
    let any_val = "package scala\nimport scala.language.`2.13`\n\
                   transparent abstract class AnyVal extends Any, Matchable {\n\
                   def getClass(): Class[? <: AnyVal] = null.asInstanceOf[Class[? <: AnyVal]]\n}\n";
    let value = "final class V(private val n: Int) extends AnyVal { def twice: Int = n * 2 }\n";
    let sources = written("anyvalunit", &[("AnyVal.scala", any_val), ("v.scala", value)]);
    let out = root().join("tmp/jvm-test/anyvalunit-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part()
        .args(["--leave-out-refused", "-d"])
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!stderr.contains("AnyVal.scala: ") && !stderr.contains("v.scala: "), "{stderr}");
    let companion = std::fs::read(out.join("V$.class")).expect("V$.class");
    assert!(companion.windows(15).any(|w| w == b"twice$extension"), "{stderr}");
}

#[test]
fn a_tuple_class_of_the_unit_extends_its_generic_tuple() {
    let tuple2 = "package scala\nimport scala.language.`2.13`\n\
                  final case class Tuple2[+T1, +T2](_1: T1, _2: T2) extends Product2[T1, T2]\n";
    let user =
        "object Use { def t: Tuple = Tuple2(1, \"a\"); def p: Int *: String *: EmptyTuple = (1, \"a\") }\n";
    let main = "object Main {\n\
                \x20 def main(args: Array[String]): Unit = {\n\
                \x20   val tup2: Tuple = 1 *: 2 *: Tuple()\n\
                \x20   tup2 match\n\
                \x20     case Tuple() => println(\"empty\")\n\
                \x20     case (1, 2) => println(\"pair\")\n\
                \x20   val any: Any = (3, 4)\n\
                \x20   println(any.isInstanceOf[NonEmptyTuple])\n\
                \x20   any match\n\
                \x20     case h *: t => println(s\"cons $h $t\")\n\
                \x20     case _ => println(\"other\")\n\
                \x20 }\n\
                }\n";
    let sources =
        written("tupleunit", &[("Tuple2.scala", tuple2), ("use.scala", user), ("main.scala", main)]);
    let unit = root().join("tmp/jvm-test/tupleunit-out");
    let _ = std::fs::remove_dir_all(&unit);
    let run = scalalib_part().arg("-d").arg(&unit).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (alone, compiled) = compile("tupleunit-alone", &sources[1]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for name in ["Use.class", "Use$.class", "Use.tasty"] {
        let bytes = |out: &Path| std::fs::read(out.join(name)).expect("a class file");
        assert!(bytes(&unit) == bytes(&alone), "{name} differs");
    }
    let class = std::fs::read(unit.join("scala/Tuple2.class")).expect("Tuple2.class");
    let has = |s: &str| class.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(!has("$times$colon") && has("productIterator"), "Tuple2.class extends *: or lacks forwarders");
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    let classpath =
        format!("{}:{}", root().join("ref/libs/scala-library-3.9.0.jar").display(), unit.display());
    let run = Command::new("java")
        .args(["-Xverify:all", "-cp", &classpath, "Main"])
        .output()
        .expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "pair\ntrue\ncons 3 (4)\n");
}

#[test]
fn var_handles_of_mixed_in_lazy_values_come_first() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "trait T { lazy val t: String = \"t\" }\n\
                class Lz extends T { lazy val a: String = \"a\"; lazy val b: String = \"b\" }\n";
    let sources = written("lazyhandles-src", &[("lz.scala", code)]);
    let (out, compiled) = compile("lazyhandles-order", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Lz.class")).expect("Lz.class");
    let at = |n: &str| class.windows(n.len()).position(|w| w == n.as_bytes()).expect(n);
    assert!(at("t$lzy1$lzyHandle") < at("b$lzy1$lzyHandle"));
    assert!(at("b$lzy1$lzyHandle") < at("a$lzy1$lzyHandle"));
}

#[test]
fn static_forwarders_of_target_names_sort_by_their_target_names() {
    let code = "import scala.annotation.targetName\n\
                object Fwd { def zz: Int = 1; @targetName(\"plusAll\") def +++(x: Int): Int = x; def `_$3`: Int = 3 }\n\
                class Fwd\n";
    let sources = written("targetforwarders-src", &[("fwd.scala", code)]);
    let (out, compiled) = compile("targetforwarders-order", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Fwd.class")).expect("Fwd.class");
    let at = |n: &str| class.windows(n.len()).position(|w| w == n.as_bytes()).expect(n);
    assert!(at("_$3") < at("plusAll") && at("plusAll") < at("zz"));
}

/// A class with lazy values and a `given` alias.
const LAZY_CLASS: &str = "class NoJdk { lazy val a: String = \"a\"; given Int = 1 }\n";

/// Runs scivolo-jvm on `source` into tmp/jvm-test/`name` with `JAVA_HOME` set to `java_home`, no
/// `java` on the `PATH`.
fn compile_with_java_home(name: &str, source: &Path, java_home: Option<&Path>) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env_remove("JAVA_HOME").env("PATH", "");
    if let Some(home) = java_home {
        command.env("JAVA_HOME", home);
    }
    (out.clone(), command.arg("-d").arg(&out).arg(source).output().expect("running scivolo-jvm"))
}

/// Class file bytes of `name` with `methods`, each its flags, name and descriptor.
fn class_bytes(name: &str, methods: &[(u16, &str, &str)]) -> Vec<u8> {
    let mut class = classfile::ClassFile::new(classfile::ACC_PUBLIC, name, "java/lang/Object", &[]);
    class.inner_classes(&[classfile::InnerClass {
        inner: "java/lang/invoke/MethodHandles$Lookup".into(),
        outer: Some("java/lang/invoke/MethodHandles".into()),
        name: Some("Lookup".into()),
        flags: classfile::ACC_PUBLIC | classfile::ACC_STATIC | classfile::ACC_FINAL,
    }]);
    for &(access, method, descriptor) in methods {
        class.method(access | classfile::ACC_ABSTRACT, method, descriptor, None);
    }
    class.bytes(&mut |_, _| None).expect("a class file")
}

/// The class file of `CountDownLatch`, whose `countDown` and `await` lazy values call.
fn count_down_latch() -> (&'static str, Vec<u8>) {
    let name = "java/util/concurrent/CountDownLatch";
    let methods = [(classfile::ACC_PUBLIC, "countDown", "()V"), (classfile::ACC_PUBLIC, "await", "()V")];
    (name, class_bytes(name, &methods))
}

/// Creates tmp/jvm-test/`name`, a JDK whose `lib/ct.sym` holds `classes`, names and class files.
fn jdk_of(name: &str, classes: &[(&str, Vec<u8>)]) -> PathBuf {
    let home = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("bin")).expect("bin");
    std::fs::create_dir_all(home.join("lib")).expect("lib");
    std::fs::write(home.join("bin/java"), "").expect("bin/java");
    let entry = |(class, bytes): &(&str, Vec<u8>)| (format!("H/java.base/{class}.sig"), bytes.clone());
    let entries: Vec<(String, Vec<u8>)> = classes.iter().map(entry).collect();
    let files: Vec<(String, &[u8])> = entries.iter().map(|(n, b)| (n.clone(), &b[..])).collect();
    jvmgen::jar::write(&home.join("lib/ct.sym"), &files, None).expect("ct.sym");
    home
}

#[test]
fn lazy_values_compile_the_same_without_a_readable_jdk() {
    let sources = written("nojdk-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (without, compiled) = compile_with_java_home("nojdk", &sources[0], None);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not compared");
        return;
    }
    let (with, compiled) = compile("withjdk", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = |dir: &Path| std::fs::read(dir.join("NoJdk.class")).expect("NoJdk.class");
    assert!(class(&without) == class(&with));
}

#[test]
fn a_lazy_value_on_a_jdk_without_var_handle_is_refused() {
    let object = class_bytes("java/lang/Object", &[]);
    let home = jdk_of("jdk8", &[("java/lang/Object", object), count_down_latch()]);
    let sources = written("oldjdk-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (out, compiled) = compile_with_java_home("oldjdk", &sources[0], Some(&home));
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success(), "{stderr}");
    assert!(stderr.contains("lazy values on a JDK without VarHandle"), "{stderr}");
    assert!(!out.join("NoJdk.class").exists());
}

#[test]
fn a_lazy_value_on_a_jdk_without_polymorphic_compare_and_set_is_refused() {
    use classfile::{ACC_PUBLIC, ACC_STATIC};
    let classes = [
        (
            "java/lang/invoke/MethodHandles",
            class_bytes(
                "java/lang/invoke/MethodHandles",
                &[(ACC_PUBLIC | ACC_STATIC, "lookup", "()Ljava/lang/invoke/MethodHandles$Lookup;")],
            ),
        ),
        (
            "java/lang/invoke/MethodHandles$Lookup",
            class_bytes(
                "java/lang/invoke/MethodHandles$Lookup",
                &[(
                    ACC_PUBLIC,
                    "findVarHandle",
                    "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;",
                )],
            ),
        ),
        (
            "java/lang/invoke/VarHandle",
            class_bytes(
                "java/lang/invoke/VarHandle",
                &[(ACC_PUBLIC, "compareAndSet", "([Ljava/lang/Object;)Z")],
            ),
        ),
        count_down_latch(),
    ];
    let home = jdk_of("jdk-plain-cas", &classes);
    let sources = written("plaincas-src", &[("nojdk.scala", LAZY_CLASS)]);
    let (out, compiled) = compile_with_java_home("plaincas", &sources[0], Some(&home));
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success(), "{stderr}");
    assert!(stderr.contains("compareAndSet is not signature polymorphic"), "{stderr}");
    assert!(!out.join("NoJdk.class").exists());
}

#[test]
fn a_pattern_of_a_generic_java_class_its_scrutinee_conforms_to_tests_null() {
    let java = "package jn;\nabstract class MainN<K, V> {}\n";
    let scala = "package jn\nclass Use[K, V] { def h(p: MainN[K, V]): Int = p match { case vn: MainN[?, ?] => 2 } }\n";
    let sources = written("javapattern-src", &[("MainN.java", java), ("Use.scala", scala)]);
    let (out, compiled) = compile_all("javapattern", &sources);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    let javac = Command::new("javac").arg("--version").output().is_ok();
    assert!(compiled.status.success() || !javac && stderr.contains("javac"), "{stderr}");
    let class = std::fs::read(out.join("jn/Use.class")).expect("jn/Use.class");
    let null_test = [0x2b, 0x4d, 0x2c, 0xc6];
    assert!(class.windows(4).any(|w| w == null_test), "no `ifnull` on the scrutinee");
}

#[test]
fn the_enclosing_method_descriptor_adds_no_inner_class() {
    let code = "class Enc {\n  def sp: java.util.Map.Entry[String, String] =\n    \
                new java.util.AbstractMap.SimpleEntry[String, String](\"a\", \"b\") {}\n}\n";
    let sources = written("enclosingmethod-src", &[("enc.scala", code)]);
    let (out, compiled) = compile("enclosingmethod", &sources[0]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Enc$$anon$1.class")).expect("Enc$$anon$1.class");
    let entry = [&[1, 0, 19][..], b"java/util/Map$Entry"].concat();
    assert!(!class.windows(entry.len()).any(|w| w == entry), "an InnerClasses entry of Map$Entry");
}

#[test]
fn the_library_sees_the_jdk_17_api() {
    let code = "package p\nabstract class E extends java.util.concurrent.Executor\n\
                trait T extends java.util.concurrent.ExecutorService\n\
                abstract class A extends E with T\n";
    let sources = written("jdk17view", &[("a.scala", code)]);
    let out = root().join("tmp/jvm-test/jdk17view-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("p/A.class")).expect("p/A.class");
    assert!(!class.windows(5).any(|w| w == b"close"), "a forwarder to JDK 19's ExecutorService.close");
}

/// Runs scivolo-jvm `--scalalib` on `files` (name, code) as the whole library into
/// tmp/jvm-test/`name`-out, with no library jar to be found (ADR 0146).
fn library_alone(name: &str, files: &[(&str, &str)]) -> (PathBuf, Output) {
    let sources = written(name, files);
    let mut command = only_with(name, &[]);
    command.arg("--scalalib");
    compile_against(&format!("{name}-out"), &sources, command)
}

#[test]
fn the_library_is_typed_from_its_sources_alone() {
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let boolean = "package scala\nfinal abstract class Boolean private extends AnyVal { def &&(x: Boolean): Boolean }\n";
    let runtime = "package scala.runtime\nclass ModuleSerializationProxy(c: Class[?])\n";
    let predef = "package scala\nobject Predef { def identity[A](x: A): A = x }\n";
    let user = "package p\nclass C { def u: Unit = (); def s: String = identity(\"s\") }\n";
    let files = [
        ("AnyVal.scala", any_val),
        ("Unit.scala", unit),
        ("Boolean.scala", boolean),
        ("Proxy.scala", runtime),
        ("Predef.scala", predef),
        ("c.scala", user),
    ];
    let (out, run) = library_alone("libalone", &files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("p/C.class")).expect("p/C.class");
    assert!(class.windows(13).any(|w| w == b"scala/Predef$"), "identity is Predef's");
}

#[test]
fn a_library_without_predef_is_refused() {
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let (_, run) = library_alone("libnopredef", &[("Unit.scala", unit), ("AnyVal.scala", any_val)]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("scala.Predef missing from the library"), "{stderr}");
}

#[test]
fn a_library_whose_predef_is_refused_names_it() {
    let unit = "package scala\nfinal abstract class Unit private extends AnyVal\n";
    let any_val = "package scala\ntransparent abstract class AnyVal extends Any, Matchable\n";
    let predef = "package scala\nimport scala.language.`2.13`\nobject Predef\n";
    let files = [("Unit.scala", unit), ("AnyVal.scala", any_val), ("Predef.scala", predef)];
    let (_, run) = library_alone("librefusedpredef", &files);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("scala.Predef missing from the library, after refusing"), "{stderr}");
    assert!(stderr.contains("Predef.scala: "), "{stderr}");
}

#[test]
fn a_tuple_class_with_a_class_parent_is_refused() {
    let code = "package scala\nimport scala.language.`2.13`\nabstract class Base\n\
                final case class Tuple2[+T1, +T2](_1: T1, _2: T2) extends Base with Product2[T1, T2]\n";
    refuses("tupleclassparent", code, "a tuple class with a class parent");
}

#[test]
fn an_alias_of_the_unit_a_library_class_refers_to_is_completed() {
    let package = "package object scala { type Iterator[+A] = scala.collection.Iterator[A] }\n";
    let user = "package scala.collection\nobject Use { def s(it: Iterator[Int]) = \
                new convert.impl.IntIteratorStepper(it) }\n";
    let sources = written("aliasunit", &[("use.scala", user), ("package.scala", package)]);
    let out = root().join("tmp/jvm-test/aliasunit-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// `scala.collection.+:.unapply`'s parameter `C & SeqOps[A, CC, C]` erases as dotty's does.
#[test]
fn a_type_parameter_in_a_scala2_intersection_erases_to_its_bound() {
    let code = "package scala.collection\nimport scala.language.`2.13`\n\
                object Dom { def one[A, C <: SeqOps[A, Seq, C]](t: C & SeqOps[A, Seq, C]): Int = 3 }\n";
    let sources = written("scala2dominator", &[("dom.scala", code)]);
    let out = root().join("tmp/jvm-test/scala2dominator-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = scalalib_part().arg("-d").arg(&out).args(&sources).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("scala/collection/Dom$.class")).expect("Dom$.class");
    let descriptor = b"(Lscala/collection/SeqOps;)I";
    assert!(class.windows(descriptor.len()).any(|w| w == descriptor), "one erases to (SeqOps)Int");
}

/// Scala 2 erasure of `Tab & C` with `C <: Ta & Tb`: `C` is one part, a class of its own, so the
/// descriptor takes `C`'s erasure `Ta`; the `LocalVariableTable` erases `C` as an abstract type,
/// which `Tab` shadows, as dotty's do.
#[test]
fn an_intersection_bound_in_a_scala2_intersection_stays_one_part() {
    let code = "package scala.collection\nimport scala.language.`2.13`\n\
                trait Ta\ntrait Tb\ntrait Tab extends Ta with Tb\n\
                object Dom { def two[C <: Ta & Tb](x: Tab & C): Int = 1 }\n";
    let sources = written("scala2andbound", &[("dom.scala", code)]);
    let out = root().join("tmp/jvm-test/scala2andbound-out");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("-d")
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let class = std::fs::read(out.join("scala/collection/Dom$.class")).expect("Dom$.class");
    let has = |s: &[u8]| class.windows(s.len()).any(|w| w == s);
    assert!(has(b"(Lscala/collection/Ta;)I"), "two erases to (Ta)Int");
    let tab = b"Lscala/collection/Tab;";
    let utf8 = [&[1, 0, tab.len() as u8][..], tab].concat();
    assert!(has(&utf8), "the LocalVariableTable types x as Tab");
}

#[test]
fn a_class_extending_a_namesake_with_statements_of_another_file_compiles() {
    let sources = written(
        "localdummyunit",
        &[
            ("a.scala", "package p\ntrait M { println(1) }\n"),
            ("b.scala", "package q\ntrait M extends p.M { println(2) }\n"),
        ],
    );
    let (_, compiled) = compile_all("localdummyunit-out", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

#[test]
fn a_javalib_member_the_jdk_lacks_is_not_found() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object R { def f = java.lang.ProcessBuilder.nullFile }";
    refuses("refusedjdk", code, "value nullFile is not a member of object ProcessBuilder");
    let code = "object R { def f(m: java.util.HashMap[String, String]) = m.usingEntry }";
    refuses(
        "refusedjdkhelper",
        code,
        "value usingEntry is not a member of java.util.HashMap[String, String]",
    );
    let code = "class R extends java.lang.management.ThreadInfo";
    refuses("refusedthreadinfo", code, "the typer does not support member not found");
}

/// Package-private JDK classes, whose members their public subclasses inherit, are inaccessible
/// (dotty's E173), and wildcard imports leave them out.
#[test]
fn package_private_jdk_classes_are_inaccessible() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object R { def f(x: java.time.chrono.ChronoLocalDateImpl[?]) = x }";
    let expected =
        "class ChronoLocalDateImpl cannot be accessed as a member of java.time.chrono.type from object R.";
    refuses("refusedjdkprivate", code, expected);
    let sources = written(
        "jdkprivateimport",
        &[
            ("a.scala", "package p\nobject Comparators { def x = 1 }\n"),
            ("b.scala", "package p\nimport java.util.*\nobject B { def y = Comparators.x }\n"),
        ],
    );
    let (_, compiled) = compile_all("jdkprivateimport-out", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let same_file = "package p\nimport java.util.*\nobject B { def y = Comparators.x }\n\
                     object Comparators { def x = 1 }\n";
    let sources = written("jdkprivateimportsame", &[("a.scala", same_file)]);
    let (_, compiled) = compile_all("jdkprivateimportsame-out", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

/// The JDK's concrete `FilterReader.close`, abstract in javalib's `Reader`, is a member of
/// `FilterReader`: a `close` without `override` is rejected, as dotty rejects it (E164).
#[test]
fn an_override_of_a_concrete_jdk_member_javalib_leaves_abstract_needs_the_modifier() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "object R { val r = new java.io.FilterReader(new java.io.StringReader(\"a\")) { def close(): Unit = () } }";
    refuses("refusedjdkclose", code, "needs `override` modifier");
}

#[test]
fn a_java_annotation_with_an_argument_that_is_no_constant_is_refused() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let code = "class R { @java.beans.Transient(sys.props.isEmpty) def f = 1 }";
    refuses("refusedannotation", code, "Java annotation arguments other than constants");
    let code = "object N { val s: \"s\" = \"s\" }\n@jdk.jfr.Name(N.s) class R extends jdk.jfr.Event";
    refuses("refusedannotationval", code, "Java annotation arguments other than constants");
    let code = "object N { def s: \"s\" = { println(\"effect\"); \"s\" } }\n@Deprecated(since = N.s + \"x\") class R";
    refuses("refusedannotationeffect", code, "Java annotation arguments other than constants");
}

#[test]
fn a_refused_file_refuses_the_unit() {
    let dir = root().join("tmp/jvm-test/refusedunit");
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let files = [
        (
            "a.scala",
            "trait Show { def text: String }\nobject Show { given Show with { def text = \"default\" } }\ndef show(using s: Show): String = s.text\n",
        ),
        (
            "b.scala",
            "import scala.language.`3.0-migration`\ngiven Show = new Show { def text = \"custom\" }\n",
        ),
        ("c.scala", "@main def run(): Unit = println(show)\n"),
    ];
    let sources: Vec<PathBuf> = files
        .iter()
        .map(|(name, code)| {
            let path = dir.join(name);
            std::fs::write(&path, code).expect("writing");
            path
        })
        .collect();
    let (out, compiled) = compile_all("refusedunit-out", &sources);
    assert!(!compiled.status.success());
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(stderr.contains("b.scala: "), "{stderr}");
    assert!(!out.exists(), "{out:?} written");

    let _ = std::fs::remove_dir_all(&out);
    let left_out = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--leave-out-refused", "-d"])
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(!left_out.status.success());
    assert!(out.join("run.class").exists(), "{}", String::from_utf8_lossy(&left_out.stderr));
}

#[test]
fn a_conversion_whose_members_both_apply_is_refused() {
    let code = "import scala.language.implicitConversions\n\
                trait Name[A]:\n  def name: String\n\
                given [X]: Name[X] with\n  def name = \"generic\"\n\
                class Box:\n  def get(s: String): String = s\n\
                class Ops[A](b: Box):\n\
                \x20 def get(x: List[A])(using n: Name[A]): String = n.name\n\
                \x20 def get(x: A)(using n: Name[A]): String = n.name\n\
                given [A]: Conversion[Box, Ops[A]] = Ops(_)\n\
                object Viewambiguous:\n  def run = Box().get(List(1))\n";
    refuses("viewambiguous", code, "ambiguous overload");
}

#[test]
fn private_static_members_are_named_by_their_object() {
    let source = root().join("tests/jvm/privatestatics/privatestatics.scala");
    let (out, compiled) = compile("privatestatics-names", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = std::fs::read(out.join("Base.class")).expect("Base.class");
    assert!(
        class.windows(b"Base$$$hidden".len()).any(|w| w == b"Base$$$hidden"),
        "dotty's name Base$$$hidden"
    );
}

/// The `InnerClasses` entries of class file `class` of the program `code` compiles to, as
/// (inner class, outer class, flags).
fn inner_classes(name: &str, code: &str, class: &str) -> Vec<(String, Option<String>, u16)> {
    inner_classes_of(name, &[(&format!("{name}.scala"), code)], class)
}

/// The `InnerClasses` entries of class file `class` of the sources `files` compile to.
fn inner_classes_of(name: &str, files: &[(&str, &str)], class: &str) -> Vec<(String, Option<String>, u16)> {
    let sources = written(&format!("{name}-src"), files);
    let (out, compiled) = compile_all(name, &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let class = classfile::read(&std::fs::read(out.join(class)).expect("the class file")).unwrap();
    class.inner_classes.into_iter().map(|c| (c.inner, c.outer, c.flags)).collect()
}

#[test]
fn a_deeply_nested_local_class_lists_the_classes_it_is_in_after_lifting() {
    let code = "object LiftInner:\n  def nested(n: Int): String =\n    class Outer:\n      \
                def show: String =\n        class Inner:\n          def show: String =\n            \
                class Deepest:\n              def show = \"deep\"\n            Deepest().show\n        \
                Inner().show + n\n    Outer().show\n";
    let entries = inner_classes("liftinner", code, "LiftInner$Deepest$1.class");
    let names: Vec<&str> = entries.iter().map(|(inner, _, _)| inner.as_str()).collect();
    assert_eq!(names, ["LiftInner$Deepest$1", "LiftInner$Inner$1"]);
}

#[test]
fn a_doubly_nested_java_class_lists_its_java_outer_class_with_its_own_flags() {
    let redirect = |access: &str| {
        format!(
            "object RedirectType:\n  def t: ProcessBuilder.Redirect.Type = \
             ProcessBuilder.Redirect.INHERIT.`type`()\n  def pipe = {access}\n"
        )
    };
    let (outer, ty) = ("java/lang/ProcessBuilder$Redirect", "java/lang/ProcessBuilder$Redirect$Type");
    use classfile::{ACC_ABSTRACT, ACC_ENUM, ACC_FINAL, ACC_PUBLIC, ACC_STATIC};
    let (redirect_flags, enum_flags) =
        (ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT, ACC_PUBLIC | ACC_STATIC | ACC_FINAL | ACC_ENUM);
    let expected = |ty_flags| {
        vec![
            (outer.to_owned(), Some("java/lang/ProcessBuilder".to_owned()), redirect_flags),
            (ty.to_owned(), Some("java/lang/ProcessBuilder$Redirect$".to_owned()), ty_flags),
        ]
    };
    let plain = inner_classes("redirecttype", &redirect("0"), "RedirectType$.class");
    assert_eq!(plain, expected(enum_flags));
    let sealed =
        inner_classes("redirectpipe", &redirect("ProcessBuilder.Redirect.Type.PIPE"), "RedirectType$.class");
    assert_eq!(sealed, expected(enum_flags & !ACC_FINAL | ACC_ABSTRACT));
}

#[test]
fn a_java_enum_is_abstract_once_matched_or_of_a_java_source() {
    use classfile::{ACC_ABSTRACT, ACC_ENUM, ACC_PUBLIC, ACC_STATIC};
    let sealed = ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT | ACC_ENUM;
    let matched = "object MatchState:\n  def f(t: Thread.State): Int = t match { case _ => 1 }\n";
    let state = ("java/lang/Thread$State".to_owned(), Some("java/lang/Thread".to_owned()), sealed);
    assert_eq!(inner_classes("matchstate", matched, "MatchState$.class"), [state]);
    let java = "public class Palette {\n  public enum Color { RED, GREEN }\n}\n";
    let scala = "object UseColor:\n  def f(c: Palette.Color): Int = c.ordinal\n";
    let files = [("Palette.java", java), ("UseColor.scala", scala)];
    let color = ("Palette$Color".to_owned(), Some("Palette".to_owned()), sealed);
    assert_eq!(inner_classes_of("usecolor", &files, "UseColor$.class"), [color]);
}

#[test]
fn bare_universal_members_in_package_objects_refer_to_imports() {
    runs_on_the_jvm("bareuniversals", "bareuniversals");
}

/// The feature release of the `java` on the PATH, none without one.
fn java_release() -> Option<u16> {
    let out = Command::new("java").args(["-XshowSettings:properties", "-version"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    let line = text.lines().find_map(|l| l.trim().strip_prefix("java.specification.version = "))?;
    line.trim().parse().ok()
}

#[test]
fn java_output_version_sets_the_class_file_version_and_the_jdk_api() {
    let Some(release) = java_release().filter(|&r| r >= 21) else {
        return eprintln!("no java of release 21 or later on the PATH: skipped");
    };
    runs_on_the_jvm("javaoutputversion", "javaoutputversion");
    let class = root().join("tmp/jvm-test/javaoutputversion/javaoutputversion.class");
    let bytes = std::fs::read(class).expect("the class file");
    assert_eq!(u16::from_be_bytes([bytes[6], bytes[7]]), 65);

    let code = "//> using options -java-output-version 17\n\
                object Release17:\n  def s = new java.lang.StringBuilder().repeat(\"ab\", 2)\n";
    refuses("javaoutputversion17", code, "value repeat is not a member of StringBuilder");
    let newer = format!("//> using options -release:{}\nobject Newer\n", release + 1);
    refuses("javaoutputversionnewer", &newer, "release");
}

/// `Formatter.locale`, which javalib's `Formatter` inherits from its helper `FormatterImpl`
/// that no JDK has, is found.
#[test]
fn members_inherited_from_javalib_helpers_are_found() {
    runs_on_the_jvm("javalibhelperparents", "javalibhelperparents");
}

#[test]
fn members_of_javalib_classes_an_older_jdk_lacks_are_not_found() {
    if java_release().is_none_or(|r| r < 21) {
        return eprintln!("no java of release 21 or later on the PATH: skipped");
    }
    let code = "//> using options -java-output-version 17\n\
                object First:\n  def f = new java.util.ArrayList[Int]().getFirst()\n";
    refuses("javaoutputversiongetfirst", code, "value getFirst is not a member of java.util.ArrayList[Int]");
}

/// javalib's `SequencedCollection`, which JDK 17 lacks, is not found under
/// `-java-output-version 17` (dotty: E008, E006); javalib's `ArrayList`, which extends it, is.
#[test]
fn javalib_classes_an_older_jdk_lacks_are_not_found() {
    if java_release().is_none_or(|r| r < 21) {
        return eprintln!("no java of release 21 or later on the PATH: skipped");
    }
    let selected = "//> using options -java-output-version 17\n\
                    object Seq17:\n  def f(s: java.util.SequencedCollection[Int]) = s.size\n";
    let missing = "type SequencedCollection is not a member of java.util\n";
    refuses("javaoutputversionsequenced", selected, missing);
    let imported = "//> using options -java-output-version 17\nimport java.util.*\n\
                    object Seq17b:\n  def f(s: SequencedCollection[Int]) = s.size\n";
    refuses("javaoutputversionsequencedimport", imported, "unresolved name SequencedCollection");
    let nested = "//> using options -java-output-version 17\n\
                  object Nested17:\n  def f(b: Thread.Builder) = b\n";
    refuses("javaoutputversionnested", nested, "type Builder is not a member of object Thread");
    let source = root().join("tmp/jvm-test/javaoutputversionarraylist.scala");
    let code = "//> using options -java-output-version 17\n\
                object List17:\n  def n = new java.util.ArrayList[Int]().size\n";
    std::fs::write(&source, code).expect("writing");
    let (_, compiled) = compile("javaoutputversionarraylist", &source);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
}

/// A class extending javalib's `ArrayList` under `-java-output-version 17` need not implement
/// the abstract members of `SequencedCollection`, which JDK 17 lacks.
#[test]
fn classes_extending_javalib_classes_skip_members_of_classes_an_older_jdk_lacks() {
    if java_release().is_none_or(|r| r < 21) {
        return eprintln!("no java of release 21 or later on the PATH: skipped");
    }
    runs_on_the_jvm("javaoutputversioninherit", "javaoutputversioninherit");
}

/// `AccessControlException`, final in javalib only, has subclasses and the JDK's constructors.
#[test]
fn classes_final_in_javalib_only_are_extended() {
    runs_on_the_jvm("jdkfinality", "jdkfinality");
}

/// The type a pattern binds below `AccessControlException`, final in javalib only, is not that class.
#[test]
fn types_bound_below_a_class_final_in_javalib_only_stay_abstract() {
    let code = "import java.security.AccessControlException as E\n\
                class Cell[T](var value: T)\ncase class Box[T <: E](cell: Cell[T])\n\
                def put(b: Any): Unit = b match\n  case Box(cell) => cell.value = new E(\"base\")\n  case _ =>\n";
    refuses("finalinjavalibbound", code, "5:33: Found");
}

/// Classes final in the JDK only (`Character`) or in both are not extended.
#[test]
fn classes_final_in_the_jdk_are_not_extended() {
    if java_release().is_none_or(|r| r < 21) {
        return eprintln!("no java of release 21 or later on the PATH: skipped");
    }
    for (class, parent) in [
        ("Character", "java.lang.Character('a')"),
        ("WrongThreadException", "java.lang.WrongThreadException(\"a\")"),
        ("MathContext", "java.math.MathContext(1)"),
        ("String", "java.lang.String(\"a\")"),
    ] {
        let code = format!("class Sub extends {parent}\n");
        let message = format!("class Sub cannot extend final class {class}");
        refuses(&format!("finalinjdk{class}"), &code, &message);
    }
}

#[test]
fn java_output_version_sets_the_release_of_javac() {
    if java_release().is_none_or(|r| r < 18) || Command::new("javac").arg("--version").output().is_err() {
        return eprintln!("no java of release 18 or later and javac on the PATH: skipped");
    }
    let java = "package jr;\npublic class J { public static int one() { return 1; } }\n";
    let scala = "//> using options -java-output-version 17\npackage jr\nobject UseJ { def f = J.one() }\n";
    let sources = written("javacrelease-src", &[("J.java", java), ("UseJ.scala", scala)]);
    let (out, compiled) = compile_all("javacrelease", &sources);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    for class in ["jr/J.class", "jr/UseJ.class"] {
        let bytes = std::fs::read(out.join(class)).expect(class);
        assert_eq!(u16::from_be_bytes([bytes[6], bytes[7]]), 61, "{class}");
    }
}

/// `new C(using 1)` where the only clause of `C` is `implicit`, also of a parent class, trait and
/// enum case, passes the arguments after the empty clause dotty puts first.
#[test]
fn using_arguments_reach_an_implicit_constructor_clause() {
    runs_on_the_jvm("implicitctorusing", "implicitctorusing");
}

/// An extension method is never as good as the `apply` of another alternative's result, so dotty
/// reports this call as ambiguous (#1103).
#[test]
fn an_extension_method_does_not_win_over_the_apply_of_a_result() {
    let code = "object O:\n  extension (x: String) def f: String = \"extension\"\n  \
                def f: Any => String = _ => \"function\"\n\
                object X:\n  def main(args: Array[String]): Unit = println(O.f(\"a\"))\n";
    refuses("extensionapply", code, "Ambiguous overload");
}

/// Extension methods of an opaque type of a package are found through its exported alias (#1211).
#[test]
fn extensions_of_an_exported_opaque_type_are_found() {
    runs_on_the_jvm("exportedopaqueextensions", "chess.exportedopaqueextensions");
}

/// Below Scala 3.4 an implicit search sees the givens defined after it (#1195).
#[test]
fn later_givens_are_found_by_old_searches() {
    runs_on_the_jvm("latergivens", "latergivens");
}

/// The tuple of an infix call stays one argument where overloaded extension methods are told
/// apart by it, as dotty resolves them by their second clause (#1198).
#[test]
fn an_infix_tuple_is_one_argument_of_overloaded_extensions() {
    let code = "class Box\nextension (b: Box)\n  def over(x: Int, y: Int): Int = x\n  \
                def over(x: String): Int = 0\n\
                object X:\n  def main(args: Array[String]): Unit = println(Box() `over` (1, 2))\n";
    refuses("infixoverloads", code, "Required: String");
}

/// A top-level `class P$X` and a class `X` of `object P` are refused, not written to one class
/// file, in one file and in two files of either order (#1319).
#[test]
fn classes_of_one_binary_name_are_refused() {
    let message = "a.P$X and a.P$X produce classes that overwrite one another";
    let (top, nested) = ("package a\nclass P$X { def v = \"top\" }\n", "package a\nobject P { class X }\n");
    refuses("binaryclash", &format!("{top}object P {{ class X }}\n"), message);
    let dir = root().join("tmp/jvm-test/binaryclash-src");
    std::fs::create_dir_all(&dir).expect("tmp/jvm-test");
    let files = [dir.join("a.scala"), dir.join("b.scala")];
    std::fs::write(&files[0], top).expect("writing");
    std::fs::write(&files[1], nested).expect("writing");
    for order in [[0, 1], [1, 0]] {
        let (_, compiled) = compile_all("binaryclash2", &order.map(|i| files[i].clone()));
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.matches(message).count() == 1, "{stderr}");
    }
}

/// A clause selecting an alias refinement with a wildcard body of its first parameter,
/// `(t: T4 { type F[x] = Map[x, ?] })(x: t.F[Int])`, takes `Map[Int, ?]` (#1328).
#[test]
fn clauses_selecting_wildcard_alias_refinements_take_the_alias() {
    runs_on_the_jvm("onerunrefinementaliases", "onerunrefinementaliases");
}

/// `Symbol.flags` has `JavaDefined` on a Java class and its object, no `Synthetic` on that object, and
/// `Deferred` on a class type parameter read from TASTy (#871).
#[test]
fn flags_tell_java_classes_and_type_parameters_of_tasty() {
    let lib = r#"package r3
import scala.quoted.*
class Box[A]
object M:
  inline def f[T]: String = ${ fImpl[T] }
  def fImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val c = TypeRepr.of[T].typeSymbol
    val o = c.companionModule
    val tp = c.typeMember("A")
    Expr(
      s"class JavaDefined=${c.flags.is(Flags.JavaDefined)} " +
        s"object JavaDefined=${o.flags.is(Flags.JavaDefined)} Synthetic=${o.flags.is(Flags.Synthetic)} " +
        s"type param A Deferred=${tp.flags.is(Flags.Deferred)}"
    )
"#;
    let user = r"object U:
  def main(args: Array[String]): Unit =
    println(r3.M.f[java.util.ArrayList[Int]])
    println(r3.M.f[r3.Box[Int]])
";
    let (compiled, printed) = macro_use("javaflags", lib, user, "U");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    if let Some(printed) = printed {
        assert_eq!(
            printed,
            "class JavaDefined=true object JavaDefined=true Synthetic=false type param A Deferred=false\n\
             class JavaDefined=false object JavaDefined=false Synthetic=true type param A Deferred=true\n"
        );
    }
}
