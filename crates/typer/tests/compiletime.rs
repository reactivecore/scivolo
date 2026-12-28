//! The `scala.compiletime` expansions the inliner refuses rather than diverge from dotty, and
//! the local givens its searches find.

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump, library_jars};

const PRELUDE: &str = "import scala.compiletime.*\ntrait Show[T] { def show(t: T): String }\n\
    object Show { given Show[Int] = new Show[Int] { def show(t: Int) = \"\" } }\n";

const CASES: &[(&str, &str)] = &[
    (
        "trait Sh[A]; class Plain; def sh[A](a: A)(using Sh[A]): Int = 1; \
         object O { def g = testing.typeCheckErrors(\"List(1).map((x: Int) => sh(new Plain))\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "object O { def n(x: Int, y: Int) = x; def g = testing.typeCheckErrors(\"n(1, x = 2)\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "trait Sh[A]; class Plain; def sh[A](a: A)(using Sh[A]): Int = 1; \
         object O { def m(x: Int) = x; def g = testing.typeCheckErrors(\"O.m(if true then sh(new Plain) else 2)\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "trait Sh[A]; class Plain; def sh[A](a: A)(using Sh[A]): Int = 1; \
         object O { def m(x: Int) = x; def g = testing.typeCheckErrors(\"O.m(x = sh(new Plain))\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "object O { given a: Show[String] = new Show[String] { def show(t: String) = \"\" }; \
         given b: Show[String] = a; inline def f: Boolean = summonFrom { case _: Show[String] => true }; \
         def g = f }",
        "ambiguous implicit arguments",
    ),
    ("object O { def g = codeOf(List(1, 2)) }", "codeOf an argument"),
    ("object O { def h(using i: Int) = i; given Int = 3; def g = codeOf(h) }", "codeOf an argument"),
    ("object O { inline def f(x: Int): String = codeOf(x); def g(y: Int) = f(y + 1) }", "codeOf an argument"),
    ("object O { def g(y: Int) = codeOf(`y`) }", "codeOf an argument"),
    ("object O { import scala.Predef.{print as p}; def g = codeOf(p(1)) }", "codeOf an argument"),
    (
        "given Int = 1; object I { given Int = 3 }; object H { inline def s: Int = summonInline[Int] }; \
         class C(val a: Int) { import I.given; def this() = this(H.s) }",
        "implicit search of an inline call in this(...) of a class with implicits",
    ),
    (
        "object Y { type U = Long }; import Y.*; object Z { type U = Int }; trait B[T]; \
         object M { import S.h.*; object R extends B[U] }; \
         object S { val h = { def q: Any = M.R; Z } }",
        "cyclic reference",
    ),
    (
        "class Setter[A, B]; class Getter[A, B]; \
         object O { def later[C](o: Setter[Int, C], c: C): Int = 1; val getter = new Getter[Int, Int]; \
         def g = testing.typeCheckErrors(\"later(getter, 1)\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "import scala.util.boundary; import boundary.Label; object either { \
         inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = boundary(Right(body)); \
         extension [E, A](inline t: Either[E, A]) transparent inline def ok(): A = \
         summonFrom { case given Label[Either[E, Nothing]] => t.toOption.get } }; import either.ok; \
         object O { val fail1: Either[Int, String] = Left(1); \
         def g = testing.typeCheckErrors(\"val r: Either[Int, Int] = either(fail1.ok())\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "import scala.util.boundary; import boundary.Label; object either { \
         inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = boundary(Right(body)) }; \
         object Ok { transparent inline def unapply(t: Either[Int, String]): Option[String] = \
         summonFrom { case given Label[Either[Int, Nothing]] => t.toOption } }; \
         object O { val fail1: Either[Int, String] = Left(1); \
         def g = testing.typeCheckErrors(\"val r: Either[Int, Int] = either(fail1 match { case Ok(s) => s })\") }",
        "typeCheckErrors of code with errors it cannot list",
    ),
    (
        "object O { def g = testing.typeCheckErrors(\"val s: org.w3c.dom.Node = null; s.getNodeNam\") }",
        "unresolved name org",
    ),
    ("object O { def g = testing.typeChecks(\"val s: org.w3c.dom.Node = null\") }", "unresolved name org"),
];

/// Calls of `typeChecks` whose code an attempt undone in it refused, with their answers.
const UNDONE_ATTEMPTS: &[(&str, &str)] = &[
    ("z.n(x = zzzzq, y = 1)", "#Boolean:\"false\""),
    ("z.n(y = zzzzq, x = 1)", "#Boolean:\"false\""),
    ("z.n(x = 1, y = 1)", "#Boolean:\"true\""),
];

#[test]
fn type_checks_after_undone_refusals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(code, answer) in UNDONE_ATTEMPTS {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "{PRELUDE}class Baz {{ def n(x: Int, y: Int): Int = x + y }}\n\
             object O {{ val z = Baz(); def g = testing.typeChecks(\"{code}\") }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if actual.starts_with("== unsupported") || !actual.contains(answer) {
            failures.push(format!("{code}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The definitions of the calls of `typeChecks` in `CHECKED`.
const CHECKED_DEFS: &str = "extension [T](t: T)(using s: Show[T]) def shown: String = s.show(t)\n\
    given Show[Option[Int]] = new Show[Option[Int]] { def show(t: Option[Int]) = \"o\" }\n\
    case class X(i: Int)\n\
    class A { def p(i: Int, g: Int => Int): Int = g(i) }\n\
    object G { def f(b: Boolean): Int = 1; def f(s: String): Int = 2 }\n\
    object H { def f(i: Int): Int = i; def f(s: String): String = s }\n\
    trait Wr[A]; trait OWr[A] extends Wr[A]\n\
    def tl(i: Int): Int = i\n\
    object Pj { def pf[T](t: T)(implicit w: OWr[T]): Int = 1; val wr: Wr[Int] = ???; val ow: OWr[Any] = ??? }\n\
    class Jf { def obj[T](t: T)(implicit w: OWr[T]): Int = 1 }\n\
    def json[T](f: Jf => T): T = f(Jf())\n";

/// Calls of `typeChecks` in `object O { val a: A = A(); import G.f; ... }` whose code dotty
/// rejects or accepts, with its answers.
const CHECKED: &[(&str, &str)] = &[
    ("X(1).shown", "#Boolean:\"false\""),
    ("Option(1).shown", "#Boolean:\"true\""),
    ("Option(1).zzzq", "#Boolean:\"false\""),
    ("Option(1).shown.length", "#Boolean:\"true\""),
    ("Option(1).shown.zzzq", "#Boolean:\"false\""),
    ("a.toString.zzzq", "#Boolean:\"false\""),
    ("a.p(1, f)", "#Boolean:\"false\""),
    ("a.p(1, H.f)", "#Boolean:\"true\""),
    ("class V[+B] { def g(b: B): Unit = () }", "#Boolean:\"false\""),
    ("class V[+B] { def g: B = ??? }", "#Boolean:\"true\""),
    ("class W[B <: Int]; val w: W[String] = ???", "#Boolean:\"false\""),
    ("class W[B <: Int]; val w: W[Int] = ???", "#Boolean:\"true\""),
    ("tl(true)", "#Boolean:\"false\""),
    ("tl(1)", "#Boolean:\"true\""),
    ("Pj.pf(1)(Pj.wr)", "#Boolean:\"false\""),
    ("Pj.pf(1)(Pj.ow)", "#Boolean:\"true\""),
    ("{ val so: collection.StringOps = ???; so.sortBy(c => c)(1) }", "#Boolean:\"false\""),
    ("{ val so: collection.StringOps = ???; so.sortBy(c => c)(Ordering.Char) }", "#Boolean:\"true\""),
];

/// Calls of `typeChecks` on the parameter `js` of a closure in `json { js => ... }`, with their
/// answers.
const IN_CLOSURE: &[(&str, &str)] = &[
    ("js.obj(1)", "#Boolean:\"false\""),
    ("js.obj(1)(Pj.wr)", "#Boolean:\"false\""),
    ("js.obj(1)(Pj.ow)", "#Boolean:\"true\""),
];

#[test]
fn type_checks_of_code_dotty_rejects() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    let in_object = CHECKED.iter().map(|&(code, answer)| {
        (
            code,
            answer,
            format!("object O {{ val a: A = A(); import G.f; def g = testing.typeChecks(\"{code}\") }}"),
        )
    });
    let in_closure = IN_CLOSURE.iter().map(|&(code, answer)| {
        (code, answer, format!("object O {{ def g = json {{ js => testing.typeChecks(\"{code}\") }} }}"))
    });
    for (code, answer, object) in in_object.chain(in_closure) {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("{PRELUDE}{CHECKED_DEFS}{object}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if actual.starts_with("== unsupported") || !actual.contains(answer) {
            failures.push(format!("{code}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Calls of `typeChecks` of an inline derivation by `summonInline`, with their answers.
const SUMMONED: &[(&str, &str)] = &[
    ("Sh.derived[Unknown]", "#Boolean:\"false\""),
    ("Sh.derived[String]", "#Boolean:\"true\""),
    ("Sc.derived[Unknown]", "#Boolean:\"false\""),
    ("Sc.derived[List[String]]", "#Boolean:\"true\""),
];

/// A type whose candidates for `Sc[Unknown]` fail on their own implicit argument or bounds.
const FAILING_CANDIDATES: &str = "case class Derived[T](value: T)\n\
    @annotation.implicitNotFound(\"Could not find Sc for type ${T}\")\ntrait Sc[T]\n\
    trait LowSc { implicit def derivedSc[T](implicit d: Derived[Sc[T]]): Sc[T] = d.value }\n\
    object Sc extends LowSc { given Sc[String] = new Sc[String] {}\n\
    given iterableSc[C[X] <: Iterable[X], T](using Sc[T]): Sc[C[T]] = new Sc[C[T]] {}\n\
    inline def derived[T]: Sc[T] = scala.compiletime.summonInline[Sc[T]] }\n";

#[test]
fn type_checks_of_missing_summoned_implicits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(code, answer) in SUMMONED {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "import scala.compiletime.summonInline\n\
             @annotation.implicitNotFound(\"Could not find Sh for type ${{T}}\")\ntrait Sh[T]\n\
             object Sh {{ given Sh[String] = new Sh[String] {{}}; inline def derived[T]: Sh[T] = summonInline[Sh[T]] }}\n\
             case class Unknown(str: String)\n{FAILING_CANDIDATES}\
             object O {{ def g = scala.compiletime.testing.typeChecks(\"{code}\") }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if actual.starts_with("== unsupported") || !actual.contains(answer) {
            failures.push(format!("{code}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A `summonInline` that finds nothing, checked by `typeChecks` in a unit whose only `derives`
/// clause is in the block of another method, as Tapir's `SchemaGenericSemiautoTest` beside
/// `SchemaMacroScala3Test`.
const DERIVES_APART: &str = "import scala.compiletime.summonInline\n\
    @annotation.implicitNotFound(\"Could not find Sh for type ${T}\")\ntrait Sh[T]\n\
    object Sh { given Sh[String] = new Sh[String] {}; inline def derived[T]: Sh[T] = summonInline[Sh[T]] }\n\
    trait Eq[T]\nobject Eq { def derived[T]: Eq[T] = new Eq[T] {} }\n\
    case class Unknown(str: String)\n\
    object P { def f = { case class L(i: Int) derives Eq; summon[Eq[L]] } }\n\
    object O { def g = scala.compiletime.testing.typeChecks(\"Sh.derived[Unknown]\") }\n";

#[test]
fn type_checks_of_a_missing_summon_beside_a_derives_clause_apart() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", DERIVES_APART), &[], false, false);
    assert!(!actual.starts_with("== unsupported") && actual.contains("#Boolean:\"false\""), "{actual}");
}

/// The unit of `DERIVES_APART` with the `derives` clause on a top-level class, whose instance is
/// entered before the search, as Tapir's `PicklerBasicTest` with its `Fixtures`.
const DERIVES_ENTERED: &str = "import scala.compiletime.summonInline\n\
    @annotation.implicitNotFound(\"Could not find Sh for type ${T}\")\ntrait Sh[T]\n\
    object Sh { given Sh[String] = new Sh[String] {}; inline def derived[T]: Sh[T] = summonInline[Sh[T]] }\n\
    trait Eq[T]\nobject Eq { def derived[T]: Eq[T] = new Eq[T] {} }\n\
    case class Unknown(str: String)\n\
    case class L(i: Int) derives Eq\n\
    object O { def g = scala.compiletime.testing.typeChecks(\"Sh.derived[Unknown]\") }\n";

#[test]
fn type_checks_of_a_missing_summon_beside_an_entered_derives_clause() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", DERIVES_ENTERED), &[], false, false);
    assert!(!actual.starts_with("== unsupported") && actual.contains("#Boolean:\"false\""), "{actual}");
}

/// A `summonInline` that finds nothing, checked by `typeChecks` beside a given of the searched type
/// in a block of the same method that does not enclose it, as in Tapir's `PicklerBasicTest`.
const LOCAL_GIVEN_APART: &str = "import scala.compiletime.summonInline\n\
    @annotation.implicitNotFound(\"Could not find Sh for type ${T}\")\ntrait Sh[T]\n\
    object Sh { given Sh[String] = new Sh[String] {}; inline def derived[T]: Sh[T] = summonInline[Sh[T]] }\n\
    case class Unknown(str: String)\n\
    object O { def g = { { given Sh[Unknown] = new Sh[Unknown] {}; () }; \
    scala.compiletime.testing.typeChecks(\"Sh.derived[Unknown]\") } }\n";

#[test]
fn type_checks_of_a_missing_summon_beside_a_local_given_apart() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", LOCAL_GIVEN_APART), &[], false, false);
    assert!(!actual.starts_with("== unsupported") && actual.contains("#Boolean:\"false\""), "{actual}");
}

/// The unit of `DERIVES_APART` with the `derives` clause in the block around `typeChecks`.
const DERIVES_AROUND: &str = "import scala.compiletime.summonInline\n\
    @annotation.implicitNotFound(\"Could not find Sh for type ${T}\")\ntrait Sh[T]\n\
    object Sh { given Sh[String] = new Sh[String] {}; inline def derived[T]: Sh[T] = summonInline[Sh[T]] }\n\
    trait Eq[T]\nobject Eq { def derived[T]: Eq[T] = new Eq[T] {} }\n\
    case class Unknown(str: String)\n\
    object O { def g = { case class L(i: Int) derives Eq; scala.compiletime.testing.typeChecks(\"Sh.derived[Unknown]\") } }\n";

/// A `summonInline` of `typeChecks` code that the expansion refuses stays a refusal, not dotty's
/// error of a program that fails to compile.
#[test]
fn type_checks_of_a_refused_summon_beside_a_derives_clause_around() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", DERIVES_AROUND), &[], false, false);
    let decided = actual.starts_with("== unsupported") || actual.contains("#Boolean:\"false\"");
    assert!(decided && !actual.contains("E172"), "{actual}");
}

/// A `summonInline` in the expansion of a non-transparent inline method, directly and under a
/// transparent one, with an implicit `Other` of the context convertible to the searched type:
/// dotty searches after its typer and notes no conversion (`Implicits.viewExists`).
const AFTER_TYPER: &str = "import scala.compiletime.summonInline\n\
    import scala.compiletime.testing.typeCheckErrors\nimport scala.language.implicitConversions\n\
    @annotation.implicitNotFound(\"Could not find S for type ${T}\")\ntrait S[T]\n\
    object S {\n  inline def derived[T]: S[T] = summonInline[S[T]]\n  \
    transparent inline def around[T]: S[T] = derived[T]\n}\n\
    class Other\nobject Other { given Conversion[Other, S[Unknown]] = _ => new S[Unknown] {} }\n\
    case class Unknown(s: String)\nobject Imported { implicit val other: Other = new Other }\n\
    object O {\n  import Imported.*\n  def d = typeCheckErrors(\"S.derived[Unknown]\")\n  \
    def a = typeCheckErrors(\"S.around[Unknown]\")\n}\n";

#[test]
fn type_check_errors_of_a_summon_after_the_typer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", AFTER_TYPER), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    assert_eq!(actual.matches("#String:\"Could not find S for type Unknown\"").count(), 4, "messages");
    assert_eq!(actual.matches("#Int:\"44\"").count(), 4, "columns");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 2, "not one error each");
}

/// A derivation by `summonInline` whose candidates fail, one of them an inline method whose
/// expansion mismatches, checked by `typeChecks` and `typeCheckErrors`.
const INLINE_CANDIDATE: &str = "import scala.compiletime.summonInline\n\
    import scala.compiletime.testing.{typeCheckErrors, typeChecks}\n\
    @annotation.implicitNotFound(\"Could not find Sc for type ${T}\")\ntrait Sc[T]\ntrait Derived[T]\n\
    object Sc {\n  def mk[T]: Sc[T] = new Sc[T] {}\n  \
    implicit inline def va[T <: Enumeration#Value]: Sc[T] = mk[T]\n  \
    implicit def un[T](implicit d: Derived[Sc[T]]): Sc[T] = mk[T]\n  \
    inline def derived[T]: Sc[T] = summonInline[Sc[T]]\n}\n\
    case class Unknown(s: String)\n\
    object O {\n  def c = typeChecks(\"Sc.derived[Unknown]\")\n  def e = typeCheckErrors(\"Sc.derived[Unknown]\")\n}\n";

#[test]
fn type_check_errors_of_a_failing_inline_candidate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", INLINE_CANDIDATE), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    assert!(actual.contains("(Literal 474..507@484 :#Boolean:\"false\""), "typeChecks not false");
    let error = ["#String:\"Could not find Sc for type Unknown\"", "#Int:\"45\"", "ErrorKind$.Typer"];
    assert!(error.iter().all(|e| actual.contains(e)), "typeCheckErrors without the error: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 1, "not one error");
}

/// Errors in the arguments of applications in inline bodies, checked by `typeCheckErrors` (#864).
const ARGUMENT_ERRORS: &str = "import scala.compiletime.{codeOf, error, summonInline}\n\
    import scala.compiletime.testing.typeCheckErrors\ntrait K[T] { def v: String }\n\
    class Box(s: String) {\n  def and(t: String): Box = this\n  def gen[T](t: T): T = t\n  \
    def curried(a: String)(b: String): Box = this\n  def on(f: Int => K[Long]): Box = this\n}\n\
    object I {\n  inline def code(inline x: Int): String = codeOf(x) + error(\"code \" + codeOf(x))\n  \
    inline def nested(inline x: Int): String = \"a\" + (\"b\" + error(\"nested\"))\n  \
    inline def inferred(inline x: Int): String = new Box(\"\").gen(error(\"inferred\"))\n  \
    inline def explicit(inline x: Int): String = new Box(\"\").gen[String](error(\"explicit\"))\n  \
    inline def first(inline x: Int): Box = new Box(\"\").curried(error(\"first\"))(\"b\")\n  \
    inline def second(inline x: Int): Box = new Box(\"\").curried(\"a\")(error(\"second\"))\n  \
    inline def ctor(inline x: Int): Box = new Box(error(\"ctor\"))\n  \
    inline def stat(inline x: Int): Unit = { codeOf(x); error(\"stat\") }\n  \
    inline def erroneous(inline x: Int): Box = new Box(\"\").and(summonInline[K[Int]].v)\n  \
    inline def closure(inline x: Int): Box = new Box(\"\").on(y => summonInline[K[Long]])\n}\n\
    object O {\n  import I.*\n  def a = typeCheckErrors(\"code(1 + 2)\")\n  \
    def b = typeCheckErrors(\"nested(1)\")\n  def c = typeCheckErrors(\"inferred(1)\")\n  \
    def d = typeCheckErrors(\"explicit(1)\")\n  def e = typeCheckErrors(\"first(1)\")\n  \
    def f = typeCheckErrors(\"second(1)\")\n  def g = typeCheckErrors(\"ctor(1)\")\n  \
    def h = typeCheckErrors(\"stat(1)\")\n  def i = typeCheckErrors(\"erroneous(1)\")\n  \
    def j = typeCheckErrors(\"closure(1)\")\n}\n";

/// Checks that `typeCheckErrors` lists an error in an argument of a selected method as often as
/// dotty, which retypes the arguments to search a conversion of the qualifier: twice, once more
/// for each such application around it, but once with explicit type arguments, in a later clause,
/// a constructor call or a statement, and where a tree inside the argument is erroneous.
#[test]
fn type_check_errors_lists_errors_in_arguments_as_often_as_dotty() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ARGUMENT_ERRORS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let calls = actual.split("testing.Error$.apply").skip(1);
    let listed: Vec<&str> = calls.filter_map(|c| c.split("#String:\"").nth(1)?.split('"').next()).collect();
    let expected = [
        ("code 3", 2),
        ("nested", 4),
        ("inferred", 2),
        ("explicit", 1),
        ("first", 2),
        ("second", 1),
        ("ctor", 1),
        ("stat", 1),
        ("No given instance of type K[Int] was found", 1),
        ("No given instance of type K[Long] was found", 2),
    ];
    let expected: Vec<&str> = expected.iter().flat_map(|&(message, n)| vec![message; n]).collect();
    assert_eq!(listed, expected);
}

/// A wrong explicit argument to an implicit clause of a call on a local `val` of inferred type,
/// checked by `typeCheckErrors` (#885).
const INFERRED_QUALIFIER: &str = "import scala.compiletime.testing.typeCheckErrors\n\
    trait W[A]\ntrait OW[A] extends W[A]\nclass Js { def f[T](t: T)(implicit w: OW[T]): Int = 1 }\n\
    object O {\n  def g = {\n    val js = new Js\n    val w: W[Int] = new W[Int] {}\n    \
    typeCheckErrors(\"js.f(1)(w)\")\n  }\n}\n";

#[test]
fn type_check_errors_of_a_mismatch_on_an_inferred_qualifier() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", INFERRED_QUALIFIER), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let message = "#String:\"Found:    (w : W[Int])\\nRequired: OW[Int]\"";
    assert!(actual.contains(message), "typeCheckErrors without dotty's message: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 1, "not one error");
}

/// Mismatches of arguments of generic calls checked by `typeCheckErrors`, with dotty's messages
/// at column 5.
const GENERIC_ARGS: &[(&str, &str)] = &[(
    "object O { class C[T](x: T, y: Int); def g = testing.typeCheckErrors(\"C(1, \\\"a\\\")\") }",
    "#String:\"Found:    (\\\"a\\\" : String)\\nRequired: Int\"",
)];

#[test]
fn type_check_errors_of_mismatching_arguments_of_generic_calls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(case, message) in GENERIC_ARGS {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("{PRELUDE}{case}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if actual.starts_with("== ") || !actual.contains(message) || !actual.contains("#Int:\"5\"") {
            failures.push(format!("{case}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Errors of the inline expansion of implicit arguments outside the call they are arguments of:
/// those `summon` finds, at the end of the call (issue #856), and the arguments of the inline
/// parameters of transparent methods, at the argument; dotty lists columns 15, 33, 8, 8 and 19.
const ARGUMENT_EXPANSIONS: &str = "import scala.compiletime.error\n\
    import scala.compiletime.testing.typeCheckErrors\n\
    trait TC[A] { def name: String }\n\
    trait Low {\n  given second: TC[Int] = new TC[Int] { def name = \"second\" }\n}\n\
    object TC extends Low {\n  transparent inline given first: TC[Int] = error(\"first fails\")\n}\n\
    object D extends Low {\n  inline given firstD: TC[Int] = error(\"firstD fails\")\n}\n\
    object E {\n  inline given bad: TC[Int] = error(\"bad fails\")\n}\n\
    transparent inline def twice(inline x: TC[Int]): String = x.name + x.name\n\
    transparent inline def viaUsing(using inline x: TC[Int]): String = x.name\n\
    object O {\n  def s = typeCheckErrors(\"summon[TC[Int]].name\")\n  \
    def d = typeCheckErrors(\"{ import D.given; summon[TC[Int]].name }\")\n  \
    def t = typeCheckErrors(\"twice(E.bad)\")\n  \
    def u = typeCheckErrors(\"  viaUsing(using E.bad)\")\n}\n";

#[test]
fn errors_of_implicit_argument_expansions_lie_at_the_argument() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ARGUMENT_EXPANSIONS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let first = |error: &str, tag: &str| error.split(tag).nth(1)?.split('"').next().map(str::to_owned);
    let errors: Vec<(Option<String>, Option<String>)> = actual
        .split("testing.Error$.apply")
        .skip(1)
        .map(|e| (first(e, "#String:\""), first(e, "#Int:\"")))
        .collect();
    let expected = [
        ("first fails", "15"),
        ("firstD fails", "33"),
        ("bad fails", "8"),
        ("bad fails", "8"),
        ("bad fails", "19"),
    ];
    let expected: Vec<_> =
        expected.into_iter().map(|(m, c)| (Some(m.to_owned()), Some(c.to_owned()))).collect();
    assert_eq!(errors, expected, "{actual}");
}

/// `summonInline`s after the typer whose first candidate fails by `compiletime.error`: an
/// `inline given` (issue #845), a `transparent inline given`, and an `inline given` whose nested
/// `summonInline` finds nothing; dotty takes the next candidate of each.
const ERROR_CANDIDATES: &str = "import scala.compiletime.{error, summonInline}\n\
    import scala.compiletime.testing.{typeCheckErrors, typeChecks}\n\
    trait TC[A] { def name: String }\ntrait Inner[A]\n\
    trait LowTC {\n  given second: TC[Int] = new TC[Int] { def name = \"second\" }\n  \
    given secondS: TC[String] = new TC[String] { def name = \"secondS\" }\n  \
    given secondL: TC[Long] = new TC[Long] { def name = \"secondL\" }\n}\n\
    object TC extends LowTC {\n  inline given first: TC[Int] =\n    \
    inline if typeChecks(\"1 + 1\") then error(\"code type checks\") else new TC[Int] { def name = \"first\" }\n  \
    transparent inline given firstS: TC[String] = error(\"firstS fails\")\n  \
    inline given firstL: TC[Long] = new TC[Long] { def name = summonInline[Inner[Long]].toString }\n}\n\
    inline def which[A]: String = summonInline[TC[A]].name\n\
    object O {\n  def i = which[Int]\n  def s = which[String]\n  def l = which[Long]\n  \
    def e = typeCheckErrors(\"which[Int]\")\n}\n";

#[test]
fn a_candidate_failing_by_compiletime_error_after_the_typer_is_skipped() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ERROR_CANDIDATES), &[], false, true);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    for name in ["second", "secondS", "secondL"] {
        assert!(actual.contains(&format!("sym=\"LowTC.{name}\"")), "{name} not chosen: {actual}");
    }
    assert!(!actual.contains("sym=\"TC$.first"), "a failing candidate chosen: {actual}");
    assert!(!actual.contains("testing.Error$.apply"), "typeCheckErrors not empty: {actual}");
}

/// `summonInline`s after the typer whose every candidate fails by `compiletime.error` (issue
/// #854): two of one prefix, one alone; dotty names the first it tried, at column 40 and 39.
const ALL_CANDIDATES_FAIL: &str = "import scala.compiletime.{error, summonInline}\n\
    import scala.compiletime.testing.typeCheckErrors\n\
    trait TD[A] { def name: String }\n\
    trait LowD:\n  inline given secondD: TD[Int] = error(\"secondD fails\")\n\
    object TD extends LowD:\n  inline given firstD: TD[Int] = error(\"firstD fails\")\n\
    inline def whichD: String = summonInline[TD[Int]].name\n\
    trait TC[A] { def name: String }\n\
    object TC:\n  inline given first: TC[Int] = error(\"first fails\")\n\
    inline def which: String = summonInline[TC[Int]].name\n\
    object O:\n  def d = typeCheckErrors(\"whichD\")\n  def c = typeCheckErrors(\"which\")\n";

#[test]
fn a_summon_whose_candidates_all_fail_their_expansion_names_the_first() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ALL_CANDIDATES_FAIL), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    for (name, owner, column) in [("firstD", "TD", "40"), ("first", "TC", "39")] {
        let found =
            format!("I found:\\n\\n    {owner}.{name}\\n\\nBut given instance {name} in object {owner}");
        assert!(actual.contains(&found), "{name} not named: {actual}");
        assert!(actual.contains(&format!("#Int:\"{column}\"")), "column {column}: {actual}");
    }
    assert_eq!(actual.matches("testing.Error$.apply").count(), 2, "not one error each");
}

/// `summonInline`s after the typer whose two candidates fail by `compiletime.error`, the second
/// with the larger body, a statement more or the error's full name: dotty names `TD.secondD` and
/// `TE.secondE`, the failures with the largest tree.
const LARGER_SECOND_FAILURE: &str = "import scala.compiletime.{error, summonInline}\n\
    import scala.compiletime.testing.typeCheckErrors\n\
    trait TD[A] { def name: String }\n\
    trait LowD:\n  inline given secondD: TD[Int] = { println(1); error(\"secondD fails\") }\n\
    object TD extends LowD:\n  inline given firstD: TD[Int] = error(\"firstD fails\")\n\
    inline def whichD: String = summonInline[TD[Int]].name\n\
    trait TE[A] { def name: String }\n\
    trait LowE:\n  inline given secondE: TE[Int] = scala.compiletime.error(\"secondE fails\")\n\
    object TE extends LowE:\n  inline given firstE: TE[Int] = error(\"firstE fails\")\n\
    inline def whichE: String = summonInline[TE[Int]].name\n\
    object O:\n  def d = typeCheckErrors(\"whichD\")\n  def e = typeCheckErrors(\"whichE\")\n";

#[test]
fn a_summon_whose_failed_candidates_differ_in_size_does_not_name_the_first() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", LARGER_SECOND_FAILURE), &[], false, false);
    for smaller in ["TD.firstD\\n", "TE.firstE\\n"] {
        assert!(!actual.contains(smaller), "names the smaller failure {smaller}: {actual}");
    }
}

/// `summonInline`s after the typer whose first candidate fails by `requireConst` of a value that
/// is not constant, directly and in a nested `summonInline`; dotty takes `second` and `fallback`.
const REQUIRE_CONST_CANDIDATES: &str = "import scala.compiletime.{requireConst, summonInline}\n\
    def nonConst: Int = 1\n\
    trait Show[A] { def s: String }\n\
    trait LowShow {\n  given fallback: Show[Long] = new Show[Long] { def s = \"fallback\" }\n}\n\
    object Show extends LowShow {\n  \
    inline given bad: Show[Long] = { requireConst(nonConst); new Show[Long] { def s = \"bad\" } }\n}\n\
    trait TC[A] { def name: String }\n\
    trait LowTC {\n  given second: TC[Int] = new TC[Int] { def name = \"second\" }\n}\n\
    object TC extends LowTC {\n  \
    inline given first: TC[Int] = { requireConst(nonConst); new TC[Int] { def name = \"first\" } }\n  \
    inline given firstL: TC[Long] = new TC[Long] { def name = summonInline[Show[Long]].s }\n}\n\
    inline def which[A]: String = summonInline[TC[A]].name\n\
    object O {\n  def i = which[Int]\n  def l = which[Long]\n}\n";

#[test]
fn a_candidate_failing_by_require_const_after_the_typer_is_skipped() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", REQUIRE_CONST_CANDIDATES), &[], false, true);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    assert!(actual.contains("sym=\"LowTC.second\""), "second not chosen: {actual}");
    assert!(actual.contains("sym=\"LowShow.fallback\""), "fallback not chosen: {actual}");
    assert!(actual.contains("sym=\"TC$.firstL#()\""), "firstL not chosen: {actual}");
    assert!(!actual.contains("sym=\"Show$.bad"), "a failing candidate chosen: {actual}");
}

/// Argument mismatches of calls on a `summon[Box]` and on a call `q()`, which dotty lists at
/// columns 28 and 27, and the second with a view to a class whose `concat` takes an `Int`, which
/// dotty accepts.
const QUALIFIER_CALLS: &str = "import scala.language.implicitConversions\n\
    class Box { def ok[E, A](t: Either[E, A]): A = t.toOption.get }\n\
    given box: Box = Box()\n\
    class Wrap(s: String) { def concat(i: Int): String = s + i }\n\
    object O { val fail1: Either[Int, String] = Left(1); def q(): String = \"a\"\n\
    def s = scala.compiletime.testing.typeCheckErrors(\"val x: Int = summon[Box].ok(fail1)\")\n\
    def c = scala.compiletime.testing.typeCheckErrors(\"val x: Int = 1; q().concat(x)\") }\n\
    object P { implicit def toWrap(s: String): Wrap = Wrap(s); def q(): String = \"a\"\n\
    def c = scala.compiletime.testing.typeCheckErrors(\"val x: Int = 1; q().concat(x)\") }\n";

#[test]
fn type_check_errors_of_calls_on_a_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", QUALIFIER_CALLS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let errors = [
        "Found:    (O.fail1 : Either[Int, String])\\nRequired: Either[Any, Int]",
        "#Int:\"28\"",
        "Found:    (x : Int)\\nRequired: String",
        "#Int:\"27\"",
    ];
    assert!(errors.iter().all(|e| actual.contains(e)), "typeCheckErrors without the errors: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 2, "not two errors");
}

/// Argument mismatches of calls on qualifiers of generic classes with written type arguments,
/// `new Box[Int]` and quicklens's `Test1["foo"]("foo").modify["foo"](_.f)`, which dotty lists at
/// columns 19 and 45, and calls dotty accepts: with a view from `Box[Int]`, on a `Box` whose type
/// argument is inferred, and on a `modify` whose type argument is inferred.
const GENERIC_QUALIFIER_CALLS: &str = r#"import scala.language.implicitConversions
import scala.compiletime.testing.typeCheckErrors
class Box[A] { def setTo(a: A): Int = 1 }
object Box { def apply[A](): Box[A] = new Box[A]; def of[A](a: A): Box[A] = new Box[A] }
class Wrap { def setTo(s: String): Int = 2 }
case class PathModify[S, A](obj: S) { def setTo(v: A): S = obj }
extension [S](obj: S) def modify[A](path: S => A): PathModify[S, A] = PathModify(obj)
case class Test1[A](f: A)
object O {
  def b = typeCheckErrors("""new Box[Int].setTo("bar")""")
  def m = typeCheckErrors("""Test1["foo"]("foo").modify["foo"](_.f).setTo("bar")""")
  def i = typeCheckErrors("""Box().setTo("bar")""")
  def o = typeCheckErrors("""Box.of(1).setTo("bar")""")
  def r = typeCheckErrors("""Test1("foo").modify(_.f).setTo(1)""")
}
object V {
  implicit def toWrap(b: Box[Int]): Wrap = new Wrap
  def b = typeCheckErrors("""new Box[Int].setTo("bar")""")
}
"#;

#[test]
fn type_check_errors_of_calls_on_generic_qualifiers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", GENERIC_QUALIFIER_CALLS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let errors = ["Required: Int", "#Int:\"19\"", "Required: (\\\"foo\\\" : String)", "#Int:\"45\""];
    assert!(errors.iter().all(|e| actual.contains(e)), "typeCheckErrors without the errors: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 2, "not two errors");
}

/// Calls of overloaded methods selected from a qualifier that no alternative takes, which dotty
/// lists as one `NoMatchingOverload` each at the name (columns 8 and 9), and the same call where a
/// given conversion or an extension method makes it apply, which dotty accepts.
const UNMATCHED_SELECTIONS: &str = "import scala.compiletime.testing.typeCheckErrors\n\
    import scala.language.implicitConversions\n\
    class A { def f(x: Int): Int = 1; def f(x: String): Int = 2 }\n\
    class B { def f(x: Boolean): Int = 3 }\n\
    trait Output[T]; trait Stream[S, T] extends Output[T]; class Query[T]\n\
    class E[O] { def out[P](i: Output[P])(implicit s: String): E[P] = new E\n\
    def out[S, P](i: Stream[S, P])(implicit s: String): E[P] = new E }\n\
    object Api { val endpoint: E[Unit] = new E; def query[T]: Query[T] = new Query }\n\
    object Conv { given Conversion[A, B] = _ => new B }\n\
    object Ext { extension (a: A) def f(x: Boolean): Int = 4 }\n\
    object O { def plain = typeCheckErrors(\"new A().f(true)\")\n\
    def poly = typeCheckErrors(\"import Api._\\nendpoint.out(query[String])\")\n\
    def converted = typeCheckErrors(\"import Conv.given\\nnew A().f(true)\")\n\
    def extended = typeCheckErrors(\"import Ext.*\\nnew A().f(true)\") }\n";

#[test]
fn type_check_errors_of_unmatched_overloaded_selections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", UNMATCHED_SELECTIONS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let errors = ["None of the overloaded alternatives", "#Int:\"8\"", "#Int:\"9\""];
    assert!(errors.iter().all(|e| actual.contains(e)), "typeCheckErrors without the errors: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 2, "not two errors");
}

/// Overloaded selections no alternative takes but an extension method or conversion from the
/// implicit scope of the qualifier, an argument or a given in scope makes apply, which dotty
/// compiles: extensions in the companion, in a given, in an opaque type's companion and in a
/// companion's type class instance, and `BigDecimal.double2bigDecimal` for a `Float` receiver.
const VIEWED_SELECTIONS: &str = "class A { def f(x: Int): Int = 1; def f(x: String): Int = 2 }\n\
    object A { extension (a: A) def f(x: Boolean): Int = 9 }\n\
    class C { def f(x: Int): Int = 1; def f(x: String): Int = 2 }\n\
    given Ops: AnyRef with { extension (c: C) def f(x: Boolean): Int = 6 }\n\
    object M { opaque type O <: A = A; object O { def apply(): O = new A\n\
    extension (o: O) def f(x: Char): Int = 10 } }\n\
    class D { def f(x: Int): Int = 1; def f(x: String): Int = 2 }\n\
    trait Show[T] { extension (t: T) def f(x: Boolean): Int }\n\
    object D { given Show[D] with { extension (t: D) def f(x: Boolean): Int = 8 } }\n\
    object Use { def a = new A().f(true); def c = new C().f(true); def o = M.O().f('c')\n\
    def d = new D().f(true); def b = 1.5f * BigDecimal(2) }\n";

#[test]
fn viewed_overloaded_selections_are_not_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", VIEWED_SELECTIONS), &[], false, false);
    assert!(!actual.contains("overloaded alternatives"), "a false NoMatchingOverload: {actual}");
}

/// Mismatches against `T => T` and `Box[T, T]` of an open `T <: AnyVal`, which dotty reports with
/// the bounds of `T` by the variance of each occurrence, `Nothing => AnyVal`.
const MIXED_VARIANCE: &str = "object O { def m[T <: AnyVal](f: T => T): Int = 0\n\
    class Box[-A, +B]; def d[T <: AnyVal](f: Box[T, T]): Int = 0\n\
    def e = scala.compiletime.testing.typeChecks(\"val g: Int => Any = x => x; m(g)\")\n\
    def l = scala.compiletime.testing.typeCheckErrors(\"val g: Box[Int, String] = Box(); d(g)\") }\n";

#[test]
fn type_checks_of_a_mixed_variance_mismatch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", MIXED_VARIANCE), &[], false, false);
    let first = actual.lines().next().unwrap_or_default();
    assert!(!actual.starts_with("== unsupported") && actual.contains("#Boolean:\"false\""), "{first}");
    assert!(actual.contains("Required: O.Box[Nothing, AnyVal]"), "{first}");
}

/// `summonInline` derivations of classes the checked code defines, and the type each error text
/// names as dotty's does.
const LOCAL_CLASSES: [(&str, &str); 4] = [
    ("case class Unknown(s: String)\\nSc.derived[Unknown]", "Unknown"),
    ("class G[X]\\nSc.derived[List[G[Int]]]", "List[G[Int]]"),
    ("class A { class B; def f = Sc.derived[B] }", "A.this.B"),
    ("def m = { class Q; Sc.derived[Q] }", "Q"),
];

#[test]
fn type_check_errors_naming_local_classes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut failures = Vec::new();
    for (code, shown) in LOCAL_CLASSES {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "import scala.compiletime.summonInline\n\
             @annotation.implicitNotFound(\"Could not find Sc for type ${{T}}\")\ntrait Sc[T]\n\
             object Sc {{ inline def derived[T]: Sc[T] = summonInline[Sc[T]] }}\n\
             object O {{ def e = scala.compiletime.testing.typeCheckErrors(\"{code}\") }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if !actual.contains(&format!("#String:\"Could not find Sc for type {shown}\"")) {
            failures.push(format!("{code}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `typeCheckErrors` of a library's inline derivation whose `summonInline` finds nothing
/// (`inl.Sc` of `tests/inlined/lib/Lib.scala`).
const LIBRARY_DERIVATION: &str = "import scala.compiletime.testing.typeCheckErrors\nimport inl.Sc\n\
    case class Unknown(s: String)\n\
    object O { def e = typeCheckErrors(\"Sc.derived[Unknown]\") }\n";

/// Errors of `typeCheckErrors` in `inl.Ta` and `inl.Tb` of `tests/inlined/lib`, at the same
/// offsets of their sources but at different columns, in one expansion.
const SAME_SPANS: &str = "import scala.compiletime.testing.typeCheckErrors\nimport inl.{Ta, Tb}\n\
    object O { inline def both = typeCheckErrors(\"Ta.d[Int]\") ++ typeCheckErrors(\"Tb.d[Int]\"); def e = both }\n";

/// `typeCheckErrors` of an inline method defined in its code that summons from the library.
const CODE_DEFINITION: &str = "import scala.compiletime.testing.typeCheckErrors\nimport inl.Sc\n\
    case class Unknown(s: String)\n\
    object O { def e = typeCheckErrors(\"{ inline def f = compiletime.summonInline[Sc[Unknown]]; f }\") }\n";

/// The dump of `code` with `tests/inlined/lib/lib.jar`, with `inlined` its inline calls
/// expanded; `None` without the library jars.
fn with_inline_lib(code: &str, inlined: bool) -> Option<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return None;
    }
    jars.push(root.join("tests/inlined/lib/lib.jar"));
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", code), &[], false, inlined);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    Some(actual)
}

/// Code we refuse, an overloaded method of unary alternatives applied through a selection to two
/// arguments none takes, in `typeCheckErrors` called by inline library method `errorCount`, as scalatest's
/// `assertTypeError` calls it.
const REFUSED_IN_LIBRARY_CHECK: &str = "object O { def f(i: Int) = 1; def f(s: String) = 2 }\n\
    object B { def e = inl.Checks.errorCount(\"O.f(1, 2)\") }\n";

#[test]
fn refusal_in_type_checks_code_of_a_library_method_lies_at_the_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    jars.push(root.join("tests/inlined/lib/lib.jar"));
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", REFUSED_IN_LIBRARY_CHECK), &[], false, true);
    assert_eq!(actual.lines().next(), Some("== unsupported no applicable alternative @ 93"), "{actual}");
}

/// A method without parameters applied, selected from an object of a package not imported,
/// whose type dotty's message does not show (`MethodDoesNotTakeParameters`).
const UNSHOWN_SITE: &str = "package p {\n  trait EI[T]\n  \
    trait Macros { inline def derived[T]: EI[T] = new EI[T] {} }\n  object EI extends Macros\n}\n\
    package q {\n  object O { def errs = scala.compiletime.testing.typeCheckErrors(\"p.EI.derived[Int](\\\"x\\\")\") }\n}\n";

#[test]
fn type_check_errors_of_a_method_without_parameters_of_an_unshown_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", UNSHOWN_SITE), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = ["#String:\"method derived in trait Macros does not take parameters\"", "#Int:\"12\""];
    assert!(error.iter().all(|e| actual.contains(e)), "typeCheckErrors without the error: {actual}");
}

/// `typeCheckErrors` of a method without parameters applied, beside an implicit that is no view
/// and beside views that supply `apply`.
const UNRELATED_IMPLICIT: &str = "import scala.compiletime.testing.typeCheckErrors\n\
    import scala.language.implicitConversions\n\
    class Codec[T]\nclass Box\nobject Box { def make: Box = new Box }\n\
    class Holder { implicit val codec: Codec[String] = new Codec[String]\n\
      def errors = typeCheckErrors(\"Box.make(1)\") }\n\
    class Viewed { implicit def toFun(b: Box): Int => Int = _ => 1\n\
      def errors = typeCheckErrors(\"Box.make(1)\") }\n\
    class ViewedLater { def errors = typeCheckErrors(\"Box.make(1)\")\n\
      implicit val toFun: Conversion[Box, Int => Int] = b => _ => 1 }\n";

#[test]
fn type_check_errors_of_a_method_without_parameters_beside_an_unrelated_implicit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", UNRELATED_IMPLICIT), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = ":#String:\"method make in object Box does not take parameters\"";
    assert_eq!(actual.matches(error).count(), 1, "typeCheckErrors: {actual}");
}

/// Code we refuse in the completion of a value defined in the code of `typeChecks`.
const REFUSED_IN_CHECKED_COMPLETION: &str = "object O { def f(i: Int) = 1; def f(s: String) = 2 }\n\
    object B { def c = scala.compiletime.testing.typeChecks(\"object P { val x = O.f(1, 2) }\") }\n";

#[test]
fn refusal_in_a_completion_of_type_checks_code_lies_at_the_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual =
        dump(&mut u, &SourceFile::new("case.scala", REFUSED_IN_CHECKED_COMPLETION), &[], false, false);
    assert_eq!(actual.lines().next(), Some("== unsupported no applicable alternative @ 108"), "{actual}");
}

#[test]
fn type_check_errors_of_an_error_in_library_code() {
    let Some(actual) = with_inline_lib(LIBRARY_DERIVATION, false) else { return };
    let error =
        ["#String:\"Could not find Sc for type Unknown\"", "#String:\"\"", "#Int:\"57\"", "ErrorKind$.Typer"];
    assert!(error.iter().all(|e| actual.contains(e)), "typeCheckErrors without the error: {actual}");
    assert_eq!(actual.matches("testing.Error$.apply").count(), 1, "not one error");
}

#[test]
fn type_check_errors_at_one_offset_of_two_library_sources() {
    let Some(actual) = with_inline_lib(SAME_SPANS, true) else { return };
    let columns = ["#String:\"no A Int\"", "#Int:\"55\"", "#String:\"no B Int\"", "#Int:\"28\""];
    assert!(columns.iter().all(|e| actual.contains(e)), "typeCheckErrors without the columns: {actual}");
}

#[test]
fn type_check_errors_in_an_inline_method_of_the_code() {
    let Some(actual) = with_inline_lib(CODE_DEFINITION, false) else { return };
    let line = "#String:\"{ inline def f = compiletime.summonInline[Sc[Unknown]]; f }\"";
    assert!(
        actual.contains(line) && actual.contains("#Int:\"41\""),
        "typeCheckErrors without the error: {actual}"
    );
}

/// `typeCheckErrors` lists a missing implicit argument also where our words differ from dotty's
/// (#1214): dotty adds the `I found:` note to the first, and shows the `implicitNotFound` message
/// as `Sh of a.Box and b.Box²` with a `where:` clause for the second; the `implicitNotFound`
/// message of a parameter has the call's type arguments; a search of an argument's own call is
/// listed once, as dotty does not retype it.
#[test]
fn type_check_errors_list_searches_worded_otherwise() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let cases = [
        (
            "trait Semi[A]; object Semi { def apply[A](implicit ev: Semi[A]): Semi[A] = ev }; \
             trait Newtype2 { type Base; trait Tag extends Any; type Type[A] <: Base & Tag }; \
             sealed abstract class NemInstances { implicit def semiForNem[A: Semi]: Semi[NemImpl.Type[A]] = null }; \
             object NemImpl extends NemInstances with Newtype2; object Other extends NemInstances; \
             object O { import Other._; def g = testing.typeCheckErrors(\"Semi[NemImpl.Type[Char]]\") }",
            "No given instance of type Semi[NemImpl.Type[Char]] was found for parameter ev of method apply in object Semi",
        ),
        (
            "object a { class Box }; object b { class Box }; \
             @annotation.implicitNotFound(\"Sh of ${A} and ${B}\") trait Sh[A, B]; \
             object O { def g = testing.typeCheckErrors(\"summon[Sh[a.Box, b.Box]]\") }",
            "Sh of a.Box and b.Box",
        ),
        (
            "trait Sh[A]; def k[A](x: A)(using @annotation.implicitNotFound(\"no Sh for ${A}\") s: Sh[A]) = 1; \
             object O { def g = testing.typeCheckErrors(\"k(1)\") }",
            "no Sh for Int",
        ),
        (
            "trait Sh[A]; class Plain; def sh[A](a: A)(using Sh[A]): Int = 1; \
             object O { def m(x: Int) = x; def g = testing.typeCheckErrors(\"O.m(sh(new Plain))\") }",
            "No given instance of type Sh[Plain] was found",
        ),
        (
            "case class D[T](value: T); trait Sc[T]; \
             object Sc { implicit def dsc[T](implicit d: D[Sc[T]]): Sc[T] = d.value; \
             inline def derived[T]: Sc[T] = summonInline[Sc[T]] }; \
             object O { def g = testing.typeCheckErrors(\"Sc.derived[Int]\") }",
            "#String:\"No given instance of type Sc[Int] was found\"",
        ),
        (
            "trait D[T]; @annotation.implicitNotFound(\"No Sc for ${T}\") trait Sc[T]; \
             object Sc { implicit inline def va[T](implicit d: D[Sc[T]]): Sc[T] = null; \
             implicit def un[T](implicit d: D[Sc[T]]): Sc[T] = null; \
             inline def derived[T]: Sc[T] = summonInline[Sc[T]] }; \
             object O { def g = testing.typeCheckErrors(\"Sc.derived[Int]\") }",
            "#String:\"No Sc for Int\"",
        ),
        (
            "class Plain(val i: Int); object O { \
             inline def m[T]: deriving.Mirror.ProductOf[T] = summonInline[deriving.Mirror.ProductOf[T]]; \
             def g = testing.typeCheckErrors(\"m[Plain]\") }",
            "#String:\"No given instance of type scala.deriving.Mirror.ProductOf[Plain] was found. \
             Failed to synthesize an instance of type scala.deriving.Mirror.ProductOf[Plain]: \
             class Plain is not a generic product because it is not a case class\"",
        ),
    ];
    for (case, message) in cases {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("{PRELUDE}{case}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        assert!(actual.contains(message), "{case}: {actual}");
    }
}

#[test]
fn compiletime_refusals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut failures = Vec::new();
    for &(case, refusal) in CASES {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("{PRELUDE}{case}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, true);
        if !actual.starts_with(&format!("== unsupported {refusal}")) {
            failures.push(format!("{case}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Searches in inline bodies with local givens in scope, and the symbols their expansion refers
/// to in this order.
const LOCAL_GIVENS: &[(&str, &[&str])] = &[
    (
        "object O { inline def s[T]: Show[T] = summonInline[Show[T]]; \
         transparent inline def t: Show[Int] = { given x: Show[Int] = null; s[Int] }; def g = t }",
        &["O$.s#(1)", "O$._$x"],
    ),
    (
        "object O { given ls[A](using Show[A]): Show[List[A]] = null; inline def f: Int = \
         summonFrom { case s: Show[Int] => summonInline[Show[List[Int]]].hashCode }; def g = f }",
        &["O$.ls#(1,Show)", "O$._$s"],
    ),
    (
        "object O { given ls[A](using Show[A]): Show[List[A]] = null; \
         inline def s: Int = summonFrom { case _: Show[List[Long]] => 1; case _ => 2 }; \
         transparent inline def t: Int = { given x: Show[Long] = null; s }; def g = t }",
        &["O$.ls#(1,Show)", "O$._$x", "#Int:\"1\""],
    ),
    (
        "object O { given ls[A](using Show[A]): Show[List[A]] = null; \
         inline def s[T]: Show[T] = summonInline[Show[T]]; \
         transparent inline def t: Show[List[Int]] = { given x: Show[Int] = null; s[List[Int]] }; def g = t }",
        &["O$.ls#(1,Show)", "O$._$x"],
    ),
    (
        "object O { given o: Show[Int] = null; inline def s[T]: Show[T] = summonInline[Show[T]]; \
         transparent inline def t(v: Any): Show[Int] = v match { case (_, given Show[Int]) => s[Int] }; \
         def g = t((1, o)) }",
        &["O$.s#(1)", "O$._$given_Show_Int"],
    ),
    (
        "object O { given o: Show[Int] = null; inline def f(v: Any): Show[Int] = \
         v match { case given Show[Int] => summonInline[Show[Int]] }; def g = f(1) }",
        &["CaseDef", "Block", "O$._$given_Show_Int"],
    ),
    (
        "object O { inline def f: String = { def h(using x: Show[Int]) = summonInline[Show[Int]].show(1); \
         h(using null) }; def g = f }",
        &["O$._$_$x", "Show$.given_Show_Int"],
    ),
    (
        "object O { inline def s[T]: Show[T] = summonInline[Show[T]]; transparent inline def t: Show[Int] = \
         { def h(using x: Show[Int]) = s[Int]; h(using null) }; def g = t }",
        &["O$._$_$x", "O$.s#(1)", "O$._$_$x"],
    ),
];

/// A unit typed before the one of `typeChecks`: implicits in objects outside the implicit scope,
/// which dotty's message suggests to import: one that supplies `OWr[Int]` with the given of the
/// implicit scope of `Wr[Int]`, a given `Full[Int]`, and ones of `Head[Int]` and of `Ann[Int]`,
/// whose class has an `implicitNotFound` message, that need a `Need[Int]`.
const SUGGESTED: &str = "package sg\ntrait Wr[A]; trait OWr[A] extends Wr[A]; trait OFr[A] extends OWr[A]\n\
    object Wr { given Wr[Int] = null }\n\
    object OFr { implicit def fromWr[T](implicit w: Wr[T]): OFr[T] = null }\n\
    trait Full[A]; object FullI { given Full[Int] = null }\n\
    trait Head[A]; trait Need[A]; object HeadI { implicit def h[T](implicit n: Need[T]): Head[T] = null }\n\
    @annotation.implicitNotFound(\"No Ann for ${A}\") trait Ann[A]\n\
    object AnnI { implicit def a[T](implicit n: Need[T]): Ann[T] = null }\n";

/// The first line, imports and code of `typeCheckErrors` after `SUGGESTED`, with the message
/// dotty lists for it or our refusal: for a given of an imported object, which dotty's message
/// names as not imported with `import given`.
const SUGGESTIONS: &[(&str, &str, &str, &str)] = &[
    (
        "import sg.*",
        "",
        "f(1)",
        "No given instance of type sg.OWr[Int] was found for parameter w of method f in object O\\n\\n\
         The following import might fix the problem:\\n\\n  import sg.OFr.fromWr\\n\\n\"",
    ),
    (
        "import sg.*",
        "",
        "g",
        "No given instance of type sg.Full[Int] was found for parameter fu of method g in object O\\n\\n\
         The following import might fix the problem:\\n\\n  import sg.FullI.given_Full_Int\\n\\n\"",
    ),
    (
        "import sg.*",
        "",
        "k",
        "No given instance of type sg.Head[Int] was found for parameter hd of method k in object O\\n\\n\
         The following import might make progress towards fixing the problem:\\n\\n  import sg.HeadI.h\\n\\n\"",
    ),
    (
        "import sg.*",
        "import sg.FullI.*; ",
        "g",
        "No given instance of type sg.Full[Int] was found for parameter fu of method g in object O",
    ),
    (
        "package sg",
        "",
        "g",
        "No given instance of type sg.Full[Int] was found for parameter fu of method g in object O\\n\\n\
         The following import might fix the problem:\\n\\n  import sg.FullI.given_Full_Int\\n\\n\"",
    ),
    (
        "package sg",
        "",
        "n",
        "No Ann for Int\\n\\nThe following import might make progress towards fixing the problem:\\n\\n  \
         import sg.AnnI.a\\n\\n\"",
    ),
];
const UNLISTED: &str = "typeCheckErrors of code with errors it cannot list";

#[test]
fn type_checks_with_a_suggested_import() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(first, imports, code, message) in SUGGESTIONS {
        let mut u = Universe::open(&jars).expect("the library");
        dump(&mut u, &SourceFile::new("sg.scala", SUGGESTED), &[], false, false);
        let text = format!(
            "{first}\nobject O {{ def f[T](t: T)(implicit w: OWr[T]): Int = 1; \
             def g(using fu: Full[Int]) = 1; def k(using hd: Head[Int]) = 1; def n(using an: Ann[Int]) = 1; \
             def a = {{ {imports}scala.compiletime.testing.typeChecks(\"{code}\") }}; \
             def b = {{ {imports}scala.compiletime.testing.typeCheckErrors(\"{code}\").map(_.message) }} }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        let answered = message == UNLISTED || actual.contains("#Boolean:\"false\"");
        if !answered || !actual.contains(message) {
            failures.push(format!("{first} {code}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Objects with an implicit beside a mismatch `f(1)(w)` of `W[Int]` for `OW[Int]`, whose message is
/// listed without the import that dotty adds for some of them (#963, #1173).
const VIEW_ALIASES: &[&str] = &[
    "class Dp { def apply(w: W[Int], n: Int = 0): OW[Int] = null }\nobject Dv { implicit val dp: Dp = null }",
    "class Vr { def apply(ws: W[Int]*): OW[Int] = null }\nobject Rv { implicit val vr: Vr = null }",
    "object Rs { implicit val st: AnyRef { def apply(w: W[Int]): OW[Int] } = null }",
    "object Mv { implicit def c(w: W[Int], n: Int = 0): OW[Int] = null }",
    "object Mr { implicit def c(ws: W[Int]*): OW[Int] = null }",
    "class Ap { def apply(w: W[Int]): OW[Int] = null }\nobject Pv { implicit def ds: Ap = null }",
    "object Sv { given Conversion[String, OW[Int]] = null }",
    "object ShownDef { opaque type Shown = Any; object Shown { given [A]: Conversion[A, Shown] = null } }",
    "trait Cfg { type Opts }\nobject Cfg { type Aux[O] = Cfg { type Opts = O }; implicit def default[O]: Cfg.Aux[O] = null }",
    "opaque type Cap = Int\nobject Cap { given default: Cap = 16 }",
    "opaque type Fun <: W[Int] => OW[Int] = W[Int] => OW[Int]\nobject Fun { given fun: Fun = null }",
    "object Fv { implicit val fa: W[Int] => OW[Int] = null }",
    "object Cv { type C = Conversion[W[Int], OW[Int]]; implicit val c: C = null }",
    "class Ap { def apply(w: W[Int]): OW[Int] = null }\nobject Av { implicit val ap: Ap = new Ap }",
];

#[test]
fn type_check_errors_beside_implicits_of_alias_types() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut failures = Vec::new();
    for &objects in VIEW_ALIASES {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "package va\ntrait W[A]; trait OW[A] extends W[A]\n{objects}\n\
             object O {{ def f[T](t: T)(implicit w: OW[T]): Int = 1\n\
             def g(w: W[Int]) = scala.compiletime.testing.typeCheckErrors(\"f(1)(w)\").map(_.message) }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if !actual.contains("Found:    (w : va.W[Int])\\nRequired: va.OW[Int]\"") {
            failures.push(format!("{objects}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Code with an error of an argument, `x: Int`, and whether its messages are not listed: dotty
/// lists the error twice, for a method on a qualifier that is not overloaded and an error not
/// only inside the argument, or the error is inside a selection in the argument.
const RETYPED_ARGS: &[(&str, bool)] = &[
    ("q() + x.foo", true),
    ("List(x.foo)", true),
    ("O.q2(x.foo)", true),
    ("x + x.foo", false),
    ("q2(x.foo)", false),
    ("println(x.foo)", false),
    ("q() + (x.foo + 1)", true),
    ("List[Int](x.foo)", false),
    ("Some(x.foo)", true),
    ("O.q2((x.foo: Short))", true),
    ("O.q2(x.foo(1))", true),
    ("O.q2(if true then x.foo else 1)", true),
    ("O.q2(q())", false),
    ("O.q2({ lazy val y = O.q2(\\\"s\\\"); y })", true),
];

#[test]
fn type_check_errors_of_arguments_dotty_types_twice() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(code, twice) in RETYPED_ARGS {
        let mut actual = [""; 2].map(String::from);
        for (i, intrinsic) in ["typeChecks", "typeCheckErrors"].iter().enumerate() {
            let mut u = Universe::open(&jars).expect("the library");
            let text = format!(
                "object O {{ def q(): String = \"a\"; def q2(a: Int): Int = a; \
                 def a = scala.compiletime.testing.{intrinsic}(\"val x: Int = 1; {code}\") }}\n"
            );
            actual[i] = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        }
        let listed = ["is not a member of Int", "Found:"].iter().any(|m| actual[1].contains(m));
        if !actual[0].contains("#Boolean:\"false\"")
            || actual[1].contains(UNLISTED) != twice
            || listed == twice
        {
            failures.push(format!("{code}: {}\n{}", actual[0], actual[1]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Code with a mismatch in an argument, or a type argument out of its bounds, that dotty's result
/// depends on more than the types we keep: the way a parameter's type is written (`T1.X` or `X`,
/// `String` or `java.lang.String`), where a class's type argument comes from, the bounds of a
/// class's `Q >: Sub <: P` (a method body knows `Sub <: P`, tests/jvm/methodbodybounds), or a
/// function value typed once. It is refused.
const REFUSED_CODE: &[(&str, &str, &str)] = &[
    ("typeCheckErrors", "w.x(T1.x(1))", UNLISTED),
    ("typeCheckErrors", "T1.x(w.x(1))", UNLISTED),
    ("typeCheckErrors", "w.s(w.js(1))", UNLISTED),
    ("typeCheckErrors", "w.f(w.f1(1))", UNLISTED),
    ("typeCheckErrors", "w.g(x => w.f(1), w.i(\\\"s\\\"))", UNLISTED),
    ("typeCheckErrors", "w.i(bx.set(\\\"s\\\"))", UNLISTED),
    ("typeChecks", "k(p)", "outside bounds with type parameters"),
];

#[test]
fn code_dotty_decides_by_more_than_our_types_is_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(intrinsic, code, refusal) in REFUSED_CODE {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "object T1 {{ class X; def x(a: X): Int = 1 }}\n\
             class Box[A](a: A) {{ def set(a: A): Int = 1 }}\n\
             class Num; class Sub extends Num\n\
             class W {{ def i(a: Int): Int = 1; def x(a: T1.X): Int = 1\n\
             def s(a: String): Int = 1; def js(a: java.lang.String): String = a\n\
             def f(a: Int => Int): Int = 1; def g(a: Int => Int, b: Int): Int = 1; def f1(a: Function1[Int, Int]): Int = 1 }}\n\
             abstract class O[P <: Num, Q >: Sub <: P](p: P, q: Q) {{ val w = new W; val bx = new Box(1)\n\
             def k[A >: Sub, B >: A <: P](b: B): Int = 1\n\
             val a = scala.compiletime.testing.{intrinsic}(\"{code}\") }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if !actual.contains(refusal) {
            failures.push(format!("{code}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A unit with a conversion to a refinement, and code whose missing member the refinement lacks
/// (its error is listed) or declares (dotty suggests the import, which is not) (#1317).
const TO_REFINEMENT: &str = "package pa\ntype Named = AnyRef { def name: String }\n\
    object syntax { implicit def toNamed(x: Any): Named = null }\n";

#[test]
fn type_check_errors_beside_a_conversion_to_a_refinement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for (member, expected) in [("d", "value d is not a member of pb.Wrap\""), ("name", UNLISTED)] {
        let mut u = Universe::open(&jars).expect("the library");
        dump(&mut u, &SourceFile::new("pa.scala", TO_REFINEMENT), &[], false, false);
        let text = format!(
            "package pb\nclass Wrap\nobject O {{ \
             def a = scala.compiletime.testing.typeCheckErrors(\"Wrap().{member}\").map(_.message) }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if !actual.contains(expected) {
            failures.push(format!("{member}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Code whose error comes from the completion of a definition around `typeChecks`: `sa` after its
/// use has no type, which is an error of the file, not of the code (#1321).
const ERROR_AROUND: &str = "import scala.compiletime.*\nimport scala.compiletime.testing.typeChecks\n\
    trait Show[T] { def show(t: T): String }\ninline def sh[T]: Show[T] = summonInline[Show[T]]\nclass A\n\
    object p9 {\n  def m: Boolean = typeChecks(\"sh[A]\")\n  \
    implicit val sa = new Show[A] { def show(t: A) = \"a\" }\n}\n";

#[test]
fn an_error_of_a_definition_around_type_checks_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ERROR_AROUND), &[], false, false);
    assert!(actual.contains("type of implicit definition needs to be given explicitly"), "{actual}");
}

/// Units typed before the one of `typeCheckErrors`: a given, a conversion and an extension method
/// in package `fo`, which dotty's suggestions search once anything completed `fo`, as a reference
/// to `fo.Thing` does: it then suggests `import fo.FarI.given_Far_Int`, `import fo.FarC.c` and
/// `import fo.FarX.twice`, else nothing. The message of the conversion is listed without it.
const FAR: &[(&str, &str)] = &[
    ("fa.scala", "package fa\ntrait Far[A]\n"),
    (
        "fo.scala",
        "package fo\nobject FarI { given fa.Far[Int] = null }\n\
         object FarC { implicit def c(i: String): fa.Far[String] = null }\n\
         object FarX { extension (i: Int) def twice: Int = i }\nobject Thing { val v = 1 }\n",
    ),
];

#[test]
fn type_check_errors_with_a_suggestion_in_another_package() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    let cases = [
        ("p", "No given instance of type fa.Far[Int] was found for parameter fa of method p in object O"),
        ("val b: Far[String] = \\\"s\\\"", "Required: fa.Far[String]"),
        ("1.twice", UNLISTED),
    ];
    for (code, expected) in cases {
        let mut u = Universe::open(&jars).expect("the library");
        for &(name, unit) in FAR {
            dump(&mut u, &SourceFile::new(name, unit), &[], false, false);
        }
        let text = format!(
            "import fa.*\nobject O {{ val x = fo.Thing.v; def p(using fa: Far[Int]) = 1; \
             def b = scala.compiletime.testing.typeCheckErrors(\"{code}\").map(_.message) }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if !actual.contains(expected) {
            failures.push(format!("{code}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A missing implicit argument whose type has an open type variable, `Conversion[UC, P]`, with
/// the message `typeCheckErrors` lists for it; the implicit local to `h` is out of its scope, and
/// the import suggestions' search, whose roots are objects, completes `TV` and needs neither the
/// parents of `UTT`, not known yet, nor the given of trait `qh.QH`.
const OPEN_FORMAL: &str = "package qq\nclass UC(val name: String, val age: Int)\nobject M {\n  \
    inline def tw[T <: Product](pure: T): String = \"a\"\n  \
    inline def tw[T, P <: Product](pure: T)(using conv: Conversion[T, P]): String = \"b\"\n}\n\
    object O { def h = { implicit val c: Conversion[UC, (String, Int)] = u => (u.name, u.age); 1 }\n\
    def f = scala.compiletime.testing.typeChecks(\"M.tw(new UC(\\\"n\\\", 2))\"); \
    def g = scala.compiletime.testing.typeCheckErrors(\"M.tw(new UC(\\\"n\\\", 2))\").map(_.message) }\n\
    object TU { sealed trait UT; sealed trait UTT extends UT; object TV extends UT }\n\
    abstract class KQ extends qh.QH\n";

/// A unit typed before `OPEN_FORMAL`: a trait with a given of an abstract type.
const QH: &str = "package qh\ntrait QH { type Q <: AnyRef; private given q: Q = null.asInstanceOf[Q] }\n";

#[test]
fn missing_implicit_with_an_open_variable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    dump(&mut u, &SourceFile::new("qh.scala", QH), &[], false, false);
    let actual = dump(&mut u, &SourceFile::new("case.scala", OPEN_FORMAL), &[], false, false);
    let message = "No given instance of type Conversion[qq.UC, P] was found for parameter conv of method tw in \
                   object M\\n\\nwhere:    P is a type variable with constraint <: Product\\n";
    assert!(actual.contains("#Boolean:\"false\""), "{}", actual.lines().next().unwrap_or_default());
    assert!(actual.contains(message), "{actual}");
}

/// `OPEN_FORMAL` beside implicits that never supply a `Conversion[UC, P]`, as three of the
/// compiler's jar: a conversion whose result is its type parameter (`ScopedVar.toValue`), a given
/// `Conversion[String, A]` (`SettingAlias`'s) and a given `Conversion[A, Shown]` of an opaque
/// `Shown`, not a `Product` (`Formatting.ShownDef`'s).
const OPEN_FORMAL_CONVERSION: &str = "package qq\nclass UC(val name: String, val age: Int)\nobject M {\n  \
    inline def tw[T <: Product](pure: T): String = \"a\"\n  \
    inline def tw[T, P <: Product](pure: T)(using conv: Conversion[T, P]): String = \"b\"\n}\n\
    object SV { class V[T](val value: T); implicit def toValue[T <: AnyRef](v: V[T]): T = v.value }\n\
    object SA { class A; given Conversion[String, A] = _ => new A }\n\
    object SH { opaque type Shown = Any; object Shown { trait Show[A]; \
    given [A: Show]: Conversion[A, Shown] = a => a } }\n\
    object O { def f = scala.compiletime.testing.typeChecks(\"M.tw(new UC(\\\"n\\\", 2))\"); \
    def g = scala.compiletime.testing.typeCheckErrors(\"M.tw(new UC(\\\"n\\\", 2))\").map(_.message) }\n";

#[test]
fn missing_implicit_with_an_open_variable_beside_a_conversion() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", OPEN_FORMAL_CONVERSION), &[], false, false);
    let message = "No given instance of type Conversion[qq.UC, P] was found for parameter conv of method tw in \
                   object M\\n\\nwhere:    P is a type variable with constraint <: Product\\n";
    assert!(actual.contains("#Boolean:\"false\""), "{}", actual.lines().next().unwrap_or_default());
    assert!(actual.contains(message), "{actual}");
}

#[test]
fn local_givens_in_inline_searches() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(case, refs) in LOCAL_GIVENS {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("{PRELUDE}{case}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, true);
        let mut rest = actual.as_str();
        let in_order = refs.iter().all(|r| match rest.find(r) {
            Some(i) => {
                rest = &rest[i + r.len()..];
                true
            }
            None => false,
        });
        if !in_order {
            failures.push(format!("{case}: {}", actual.lines().next().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Missing givens of types with wildcard arguments, in an `implicitNotFound` text, a plain
/// message and one with the candidate it found.
const WILDCARD_GIVENS: &str = "import scala.compiletime.testing.typeCheckErrors\n\
    @annotation.implicitNotFound(\"no Show for ${A}\")\ntrait Show[A]\ntrait Tc[A]\nclass F[T]\n\
    trait Lc[A]\nobject Lc { given lst[A](using Lc[A]): Lc[List[A]] = new Lc[List[A]] {} }\n\
    object O {\n  def s = typeCheckErrors(\"summon[Show[Map[F[? >: Null <: AnyRef], List[? <: Seq[?]]]]]\")\n  \
    def t = typeCheckErrors(\"summon[Tc[F[? <: Int | String]]]\")\n  \
    def l = typeCheckErrors(\"summon[Lc[List[F[?]]]]\")\n}\n";

#[test]
fn type_check_errors_show_wildcard_arguments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", WILDCARD_GIVENS), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let errors = [
        "#String:\"no Show for Map[F[? >: Null <: AnyRef], List[? <: Seq[?]]]\"",
        "#String:\"No given instance of type Tc[F[? <: Int | String]] was found for parameter x of method summon in object Predef\"",
        "No given instance of type Lc[List[F[?]]] was found for parameter x of method summon in object Predef.",
        "Lc.lst[F[?]](/* missing */summon[Lc[F[?]]])",
        "But no implicit values were found that match type Lc[F[?]].",
    ];
    let missing: Vec<_> = errors.iter().filter(|e| !actual.contains(*e)).collect();
    assert!(missing.is_empty(), "without {missing:?}: {actual}");
}

/// Selections of a member no conversion or extension method gives, with whether the message is
/// listed: not where dotty may suggest an import, whose first parameter may take the qualifier
/// (#1420).
const MISSING_MEMBERS: &[(&str, bool)] = &[
    ("1 ++ 1", true),
    ("1.map(x => x)", true),
    ("Box(1) ++ 1", true),
    ("Box(1).other", true),
    ("Box(1).sized", false),
    ("Box(1).anything", false),
    ("Box(1).bounded", false),
    ("1.bounded", true),
    ("Box(1).conv", false),
    ("1.onOpaque", true),
    ("1.onLower", false),
];

#[test]
fn type_check_errors_of_missing_members() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut failures = Vec::new();
    for &(code, listed) in MISSING_MEMBERS {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!(
            "package lib\nclass Box(val a: Int)\nclass R {{ def conv: Int = 1 }}\nobject Ext {{ \
             extension (b: Box) def sized: Int = 1; extension (s: String) def other: Int = 1; \
             extension [T](b: T) def anything: Int = 1; extension [T <: Box](b: T) def bounded: Int = 1; \
             implicit def toR(b: Box): R = new R; opaque type O = Int; opaque type Lo >: Int = Any; \
             extension (o: O) def onOpaque: Int = 1; extension (o: Lo) def onLower: Int = 1 }}\n\
             object O {{ def a = scala.compiletime.testing.typeCheckErrors(\"{code}\") }}\n"
        );
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, false);
        if actual.contains("is not a member of") != listed || actual.contains(UNLISTED) == listed {
            failures.push(format!("{code}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
