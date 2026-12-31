//! Programs dotty rejects, beside the like programs it accepts.

use std::path::{Path, PathBuf};
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::library_jars;
use typer::{Fallback, Units};

fn universe() -> Option<Universe> {
    let libs = std::env::var_os("SCIVOLO_LIBS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"));
    let jars = library_jars(&libs);
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    Some(Universe::open(&jars).expect("the library"))
}

/// The outcome of typing `text` alone with errors taking precedence over unsupported constructs.
fn outcome(text: &str) -> Result<(), String> {
    match typed(text) {
        None | Some(Ok(())) => Ok(()),
        Some(Err(Fallback::Unsupported { what, .. })) => Err(format!("unsupported {what}")),
        Some(Err(Fallback::Errors(d))) => {
            Err(d.unique().iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("\n"))
        }
    }
}

/// Types `text` alone as `outcome` does; none without the library.
fn typed(text: &str) -> Option<Result<(), Fallback>> {
    typed_by(text, Units::errors_first())
}

/// Types `text` alone with `units`; none without the library.
fn typed_by(text: &str, units: Units) -> Option<Result<(), Fallback>> {
    Some(typed_unit(text, units)?.map(|_| ()))
}

/// Types `text` alone with `units` and the options of its `//> using options` lines into its
/// typed unit; none without the library.
fn typed_unit(text: &str, mut units: Units) -> Option<Result<typer::Typed, Fallback>> {
    let mut u = universe()?;
    let u = &mut u;
    let source = SourceFile::new("main.scala", text);
    let mut names = Names::default();
    let directives = text.lines().filter_map(|l| l.strip_prefix("//> using options "));
    let options: Vec<&str> = directives.flat_map(str::split_whitespace).collect();
    let mut p = Parser::new(&source, &mut names, Config::from_options(&options));
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).unit(root);
    assert!(!p.s.diags.has_errors(), "syntax errors in {text}");
    Some(units.type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), None))
}

/// The plain text of a final `adaptation` refusal reported as dotty's E007.
const PLAIN_MISMATCH: &str = "Found type does not conform to the required type";
/// The text of a missing `Sc[U]` whose failed candidates are not shown.
const NO_SC: &str =
    "No given instance of type Sc[U] was found for parameter x of method summon in object Predef";

/// Checks that each of `rejected`, a program and a part of its error, fails with that error and
/// that each of `accepted` is typed.
fn check(rejected: &[(&str, &str)], accepted: &[&str]) {
    if universe().is_none() {
        return;
    }
    for (text, error) in rejected {
        let got = outcome(text).expect_err(text);
        assert!(got.contains(error), "{text}: {got}");
    }
    for text in accepted {
        assert_eq!(outcome(text), Ok(()), "{text}");
    }
}

/// Checks that each program fails with exactly its errors, each a code, 0 for none, and the text
/// at whose first occurrence dotty reports it.
fn check_codes(rejected: &[(&str, &[(u16, &str)])]) {
    if universe().is_none() {
        return;
    }
    for (text, errors) in rejected {
        let expected: Vec<_> =
            errors.iter().map(|&(code, at)| (Some(code).filter(|&c| c > 0), text.find(at))).collect();
        assert_eq!(error_codes(text), expected, "{text}");
    }
}

/// An extension method that takes the receiver but fails otherwise is no misfit: no conversion replaces
/// it if its implicit argument is ambiguous.
#[test]
fn failing_extension_methods_do_not_give_way_to_conversions() {
    let program = |extensions: &str, a: &str| {
        format!(
            "import scala.language.implicitConversions\nclass A; class U\n\
             object U {{ given u1: U(); given u2: U() }}\n\
             class R {{ def go(i: Int): String = \"conv\" }}\n\
             trait Lo {{ implicit def c(a: A): R = R() }}\nclass X {{ {extensions} }}\n\
             object A extends Lo {{ {a} }}\nval r = A().go(3)\n"
        )
    };
    let (go, given) = ("extension (a: A) def go(using U)(i: Int): String = \"ext\"", "given x: X = X()");
    let overloaded = "extension (using DummyImplicit)(a: A) def go(i: Int): String = \"ext\"; \
                      extension (b: String) def go(s: String): String = s";
    let misfit = "extension (b: String) def go(i: Int): String = b";
    check(
        &[(&program(go, given), "ambiguous"), (&program("", go), "ambiguous")],
        &[&program(misfit, given), &program(overloaded, given)],
    );
}

/// A call whose function argument has an error inside its body does not convert its qualifier, one
/// whose whole body is erroneous does (dotty's `FunProto.hasErrorArg`).
#[test]
fn functions_with_an_error_inside_convert_no_qualifier() {
    let program = |body: &str| {
        format!(
            "class A {{ def h(i: Int, g: Int => Int): Any = 1 }}\n\
             class B {{ def h(i: String, g: String => Int): Any = g(i) }}\n\
             given Conversion[A, B] = _ => B()\nval r = A().h(\"a\", x => {body})\n"
        )
    };
    check(
        &[
            (&program("x.length + 1"), "length is not a member of Int"),
            (&program("{ println(x.trim); 3 }"), "trim is not a member of Int"),
        ],
        &[&program("x.length"), &program("x.charAt(0)")],
    );
}

/// Under `-source 3.6` a candidate that ranks above one with an ambiguous argument only by the other
/// scheme does not replace it, also if it is the last; dotty reports the ambiguity.
#[test]
fn a_last_candidate_heals_an_ambiguity_by_the_current_scheme() {
    let program = "//> using options -source:3.6
trait N[+T]
class Amb; object Amb { given a: Amb = Amb(); given b: Amb = Amb() }
trait P; class Q extends P
object G { given q: (a: Amb) => N[Q] = ???; given p: (d: DummyImplicit) => N[P] = ??? }
object Main { import G.given; val r = summon[N[P]] }\n";
    check(&[(program, "implicit priority change between Scala 3.6 and 3.7")], &[]);
}

/// No conversion gives a type without a constructor that of another class, as `Predef`'s of arrays
/// would `IArray`.
#[test]
fn views_do_not_supply_constructors() {
    check(
        &[
            ("class T { def f = new IArray[String] }\n", "IArray[String] does not have a constructor"),
            ("class T { def f = new IArray[String]() }\n", "IArray[String] does not have a constructor"),
            ("class T { def f = new IArray[String](10) }\n", "IArray[String] does not have a constructor"),
        ],
        &["class T { type Foo[A] = Array[A]; def f = new Foo[String](10) }\n"],
    );
}

/// A given of a constant type is as specific as one of the type of its values: neither ranks above the
/// other, though `5 <: Int` (#1590).
#[test]
fn givens_of_a_constant_type_rank_as_their_widened_ones() {
    check_codes(&[(
        "given i: Int = 3\ngiven c: 5 = 5\nval x = summon[Int]; def y = 1\n",
        &[(172, "; def y")],
    )]);
}

/// A function parameter without a type that neither the expected type nor the body gives is E081,
/// a function of another number of parameters than expected E086, and one untupled from a by-name
/// tuple an error at each parameter.
#[test]
fn function_parameters_without_a_type() {
    check_codes(&[
        ("val f = x => x\n", &[(81, "x =>")]),
        ("def k(x: Int) = x\nval f = k(y => y)\n", &[(81, "y =>")]),
        ("def f: (Int => Int) | (Int => String) = x => ???\n", &[(81, "x =>")]),
        ("trait F { def apply(a: Int)(using Int): Int }\nval f: F = a => 1\n", &[(81, "a =>")]),
        ("val f = { case 1 => 2 }\n", &[(81, "case")]),
        ("val f = x => \"\" + x\n", &[(81, "x =>")]),
        ("val f: (Int => String) | (String => Int) | Null = x => \"\" + x\n", &[(81, "x =>")]),
        ("val f: Int => Int = (x, y) => x\n", &[(86, "=> x\n")]),
        ("val f = List((1, 2)).map((x, y, z) => x)\n", &[(86, "=> x)")]),
        ("val f: (a: Int, b: Int) => Int = x => 1\n", &[(86, "=> 1")]),
        ("def k(f: (=> (Int, Int)) => Int) = 1\nval a = k((x, y) => x)\n", &[(0, "x, y"), (0, "y) =>")]),
    ]);
    check(
        &[],
        &[
            "def ov(f: Int => Int): Int = 1\ndef ov(f: (Int, Int) => Int): Int = 2\n\
           def ow(x: Int, f: Int => String): Int = 1\ndef ow(x: Int, f: (Int, String) => String): Int = 2\n\
           extension (n: Int) def each(f: Int => Int): Int = f(n)\n\
           extension (n: Int) def each(f: (Int, Int) => Int): Int = f(n, n)\n\
           val a = ov(x => x) + ov((x, y) => x) + ov(_ + _) + ow(1, _.toString) + ow(1, (a, b) => b)\n\
           val b = 1.each(x => x) + 1.each((x, y) => x + y) + List((1, 2)).map((a, b) => a + b).head\n\
           val c: (Int => Int) | Null = x => x\ndef neg(n: Int) = -n\nval d = x => neg(x)\nval e: ((Int, Int)) => Int = (x, y) => x\n",
            "val f = [R] => () => [A] => (a: A => R, b: A) => a(b)\nval x = f[Int]()(_, 3)\n",
        ],
    );
}

/// The parameters of a function value that ends a block passed to an overloaded method take the
/// types all alternatives agree on, those they do not agree on are E081.
#[test]
fn function_parameters_in_blocks_passed_to_overloaded_methods() {
    let accepted = "val s = collection.immutable.SortedSet.empty[String]\n\
                    val a = s.collect { val n = 0; { case m => m } }\n";
    check(&[], &[accepted]);
    let ov = "def ov(f: Int => Int): Int = 1\ndef ov(f: String => Int, n: Int = 0): Int = 2\n";
    let refused = format!("{ov}val a = ov {{ val n = 0; x => 1 }}\n");
    assert_eq!(universe().map(|_| outcome(&refused).is_err()), universe().map(|_| true));
}

/// A type argument of another kind than its parameter is an error: E056 for a type constructor
/// without arguments, E141 for one to a simple type parameter, E057 for a class to a higher-kinded
/// one, without a code in a type.
#[test]
fn type_arguments_of_another_kind() {
    check_codes(&[
        ("def f[A]: Int = 1\nval a = f[List]\n", &[(141, "List")]),
        (
            "import scala.language.experimental.namedTypeArguments\ndef f[A, B](b: B): B = b\n\
             def g = f[A = List](1)\n",
            &[(141, "List")],
        ),
        ("def f[F[_]]: Int = 1\nval a = f[Int]\n", &[(57, "Int]")]),
        ("class H[F[_]]\ndef a: H[Int] = ???\n", &[(0, "Int]")]),
        ("class H[F[_]]\ndef a: H[Map] = ???\n", &[(0, "Map]")]),
        ("def a: List = ???\n", &[(56, "List")]),
        (
            "final class RB[K](val k: K)\ndef raw(n: Any): Int = n match\n  case _: RB => 1\n  case _ => 0\n",
            &[(56, "RB =>")],
        ),
        (
            "final class RB[K]\ndef raw(n: Any): Int = n match\n  case _: RB @unchecked => 1\n",
            &[(56, "RB @")],
        ),
        ("def a(x: => List): Any = 1\n", &[(56, "=> List")]),
    ]);
    check(
        &[],
        &["trait Fu[F[_]]\ngiven Fu[List]()\ngiven fe: [E] => Fu[[X] =>> Either[E, X]]()\n\
           trait K[T <: AnyKind]\ngiven kl: K[List]()\ngiven ki: K[Int]()\n\
           def kind[T <: AnyKind](using K[T]): Int = 1\ndef hk[F[_]: Fu]: Int = 1\ndef no[F[_]]: Int = 2\n\
           type Id[X] = X\ntype Const[A] = [B] =>> A\nclass Fix[F[_]](val x: F[Int])\n\
           val a = kind[List] + kind[Int] + hk[List] + hk[[X] =>> Either[Int, X]] + no[Nothing] + no[Const[Int]]\n\
           val b = Fix[Id](3).x\n"],
    );
}

/// A type argument whose parameters or result have other kinds than its bound's is an error, also
/// an abstract type, a type parameter or a class (dotty's `hasSameKindAs`).
#[test]
fn type_arguments_of_another_nested_kind() {
    const BOUND: &str = "does not have the same kind as its bound";
    let h = "class H[F[G[_]]]\n";
    check(
        &[
            (&format!("{h}trait T {{ type A[X] }}\ndef f(t: T) = new H[t.A]\n"), BOUND),
            (&format!("{h}def f[A[_]] = new H[A]\n"), BOUND),
            (&format!("{h}class Foo[A]\nval a = new H[Foo]\n"), BOUND),
            ("class E[F[_]]\nval a = new E[[X] =>> [Y] =>> String]\n", BOUND),
        ],
        &[&format!(
            "{h}class Bar[A[_]]\ntrait T {{ type A[X[_]] }}\ndef f(t: T) = new H[t.A]\n\
             def g[A[X[_]]] = new H[A]\nval a = new H[Bar]\nval b = new H[[X[_]] =>> X[Int]]\n"
        )],
    );
}

/// A type application of another number of arguments than the method or type has parameters is
/// E023, of a type without parameters E053, of a method without parameters an error without code.
#[test]
fn wrong_number_of_type_arguments() {
    check_codes(&[
        ("def f[X, Y](x: X, y: Y) = x\nval a = f[Int](1, 2)\n", &[(23, "[Int]")]),
        ("def f[X](x: X) = x\nval a = f[Int, List[Int]](1)\n", &[(23, "[Int")]),
        ("def g(x: Int) = x\nval a = g[Int](1)\n", &[(0, "[Int]")]),
        ("type T = List[Int]\ndef a: T[List[Int]] = ???\n", &[(53, "T[List")]),
        ("trait C { type T; def a: T[Int] }\n", &[(53, "T[Int]")]),
        ("def a: Map[List[Int]] = ???\n", &[(23, "Map[")]),
    ]);
    check(
        &[],
        &["class App { def apply[T](x: T): T = x }\nval app = new App\ndef mk[T]: App = app\n\
           def ov[A](a: A): Int = 1\ndef ov[A, B](a: A, b: B): Int = 2\ndef c[T](using T): App = app\ngiven Int = 1\n\
           val a = app[Int](3) + mk[Int](4) + ov[Int](1) + ov[Int, Int](1, 2) + c[Int](5)\n"],
    );
}

/// A comparison of values without a `CanEqual` is E172, also of classes of the unit and under
/// strict equality.
#[test]
fn comparisons_of_unrelated_types() {
    check_codes(&[
        ("class A\nclass B\nval a = new A\nval b = a == 1\n", &[(172, "a == 1")]),
        ("case class A(i: Int) derives CanEqual\nval a = A(1)\nval b = a == \"\"\n", &[(172, "a == \"")]),
        (
            "import scala.language.strictEquality\nclass A\nval a = new A\nval b = a != a\n",
            &[(172, "a != a")],
        ),
        (
            "case class A(i: Int) derives CanEqual\ndef f(x: A) = x match { case None => 1 }\n",
            &[(172, "None")],
        ),
    ]);
    check(
        &[],
        &[
            "case class A(i: Int) derives CanEqual\nclass E1\nclass E2\ngiven CanEqual[E1, E2] = CanEqual.derived\n\
           enum Col { case R, G }\ndef cmp[T](x: T, y: Any): Boolean = x == y\n\
           def m(x: Any) = x match { case 1 => 1; case \"a\" => 2; case Nil => 3; case Col.R => 4; case _ => 5 }\n\
           val a = List(A(1) == A(1), new E1 == new E2, Col.R == Col.G, cmp(1, \"a\"), 1 == 1L, 'a' == 97, \
           (1: Any) == \"a\", null == \"a\", \"a\" == null, Some(1) == None, List(1) == Vector(1), A(1) != null)\n",
            "import scala.language.strictEquality\nimport scala.language.experimental.strictEqualityPatternMatching\n\
           sealed trait F[A]\nobject F { object B extends F[Int] }\nenum E { case X, Y }\n\
           def a[A](x: F[A]) = x match { case F.B => 1 }\ndef b(x: E) = x match { case E.X => 1; case E.Y => 2 }\n",
        ],
    );
}

/// Unions of literals compare with values of their operands' classes only, not through an alias of
/// the union nor under strict equality (#1383).
#[test]
fn comparisons_of_literal_unions() {
    check_codes(&[
        ("def f(x: 1 | \"a\") = x == 'c'\n", &[(172, "x == 'c'")]),
        ("def f(x: \"b\" | \"c\") = x match { case 1 => 1; case _ => 2 }\n", &[(172, "1 =>")]),
        ("def f(x: 1 | \"a\") = x == Some(1)\n", &[(172, "x == Some")]),
        ("type U = 1 | \"a\"\ndef f(x: U) = x == \"a\"\n", &[(172, "x == \"a\"")]),
        ("import scala.language.strictEquality\ndef f(x: 1 | \"a\") = x == 1\n", &[(172, "x == 1")]),
    ]);
    check(
        &[],
        &[
            "def f(x: 1 | \"a\", y: 2 | \"a\") = List(x == 1, 1 == x, x == 7, x == \"b\", x == y, x == null)\n\
           def g(x: 1 | \"a\") = x match { case 1 => 1; case \"a\" => 2 }\n\
           def h(x: List[1 | \"a\"], y: List[Int]) = x == y\ndef i[T <: 1 | \"a\"](x: T) = x == 1\n",
        ],
    );
}

/// A method of an empty clause without its arguments is E100, one of parameters E178 against a
/// singleton type and in statement position.
#[test]
fn methods_without_their_arguments() {
    check_codes(&[
        ("object O\ndef f(x: Int): O.type = O\nval a: O.type = f\n", &[(178, "f\n")]),
        ("def f(x: Int) = x\ndef g = { f; 2 }\n", &[(178, "f; 2")]),
        ("def f(): Int = 1\nval a: Int = f\n", &[(100, "f\n")]),
        ("def f() = 1\ndef g = { f; 2 }\n", &[(100, "f; 2")]),
    ]);
    check(
        &[],
        &["class J extends java.util.ArrayList[Int] { override def size() = 3 }\n\
           trait P { def f: Int = 1 }\ntrait Q { def g(): Int = 2; def h(n: Int): Int = n }\n\
           class PQ extends P, Q\ndef vs(xs: Int*): Int = xs.sum\n\
           def c0(f: () => Int): Int = f()\ndef c1(f: Int => Int): Int = f(1)\ndef cs(f: Seq[Int] => Int): Int = f(Nil)\n\
           def ov(f: Int => Int): Int = 1\ndef ov(s: String): Int = 2\nval pq: P & Q = new PQ\n\
           val a = new J().size + \"a\".length + pq.f + pq.g() + c0(pq.g) + c1(pq.h) + cs(vs) + ov(pq.h) + ov(\"a\")\n"],
    );
}

/// A member that is not accessible is E173, the constructor proxies of an inaccessible class with
/// a public companion E050.
#[test]
fn inaccessible_members() {
    check_codes(&[
        ("class C { private val x = 1 }\nval a = new C().x\n", &[(173, "x\n")]),
        ("class C { protected def x = 1 }\nclass D { def a(c: C) = c.x }\n", &[(173, "x }\n")]),
        ("object O { private[O] class C(i: Int) }\nval a = O.C(1)\n", &[(173, "C(1")]),
        (
            "class E { protected class V(i: Int); object V }\nclass T extends E { val a = V(27) }\n",
            &[(50, "V(27)")],
        ),
        ("object O { private[O] class C(i: Int); object C }\nval a = O.C(1)\n", &[(50, "C(1")]),
        ("object O { private def apply(i: Int) = i }\nval a = O(1)\n", &[(50, "O(1)")]),
        ("object O { class C private[O] (i: Int) }\nclass D extends O.C(1)\n", &[(173, "O.C(1)")]),
    ]);
    check(
        &[],
        &["class P protected (val n: Int) { protected class In(val k: Int); protected def s = n }\n\
           class Sub extends P(4) { def in = new In(s).k + In(2).k; class In2 extends In(5) }\n\
           object O { private[O] class C(val i: Int); object C { def one = C(1).i }; def two = C(2).i }\n\
           class E { protected class V(val i: Int) { def w = V(3).i }; object V { def one = V(1).i } }\n\
           case class S private (n: Int)\nobject S { def apply(s: String): S = new S(s.length); def two = S(2) }\n\
           val a = (new Sub).in + O.C.one + O.two + S(\"abc\").n\n"],
    );
}

/// An assignment to a value or method without a setter is E052.
#[test]
fn assignments_to_values() {
    check_codes(&[
        ("def f = { val x = 1; x = 2 }\n", &[(52, "= 2 }")]),
        ("class C { val x = 1 }\ndef f(c: C) = c.x = 2\n", &[(52, "= 2\n")]),
        ("def f(x: Int) = { x = 2 }\n", &[(52, "= 2 }")]),
        ("object O\ndef f = { O = 2 }\n", &[(52, "= 2 }")]),
    ]);
    check(
        &[],
        &[
            "import scala.language.dynamics\nclass S { private var v = 0; def x: Int = v; def x_=(n: Int): Unit = v = n; var y = 1 }\n\
           class D extends Dynamic { def selectDynamic(n: String): Int = 1; def updateDynamic(n: String)(v: Int): Unit = () }\n\
           case class Ce(var c: Int)\nextension (c: Ce) { def tw: Int = c.c; def tw_=(n: Int): Unit = c.c = n }\n\
           def f(s: S, d: D, c: Ce, a: Array[Int]) = { s.x = 5; s.x += 2; s.y = 7; d.foo = 3; c.tw = 8; c.c += 1; a(0) = 9; a(1) += 1 }\n",
        ],
    );
}

/// The application of a value without `apply` is E050, also without arguments and of an applied
/// method.
#[test]
fn applications_of_values() {
    check_codes(&[
        ("object O\nval a = O()\n", &[(50, "O()")]),
        ("class B\nlazy val b = new B\nval a = b(1)\n", &[(50, "b(1)")]),
        ("class B\ndef g(x: Int) = new B\nval a = g(1)(2)\n", &[(50, "(1)(2)")]),
        ("class B\nval a = (new B)(1)\n", &[(50, "new B)(1)")]),
    ]);
    check(
        &[],
        &[
            "class App { def apply[T](x: T): T = x }\nval app = new App\nclass N(val k: Int)\n\
           extension (n: N) def apply(m: Int): Int = n.k + m\n\
           def rf: { def apply(c: Int): Int } = new Selectable { def apply(c: Int): Int = c }\n\
           def cur(a: Int)(b: Int): Int = a + b\ndef fn(a: Int): Int => Int = a + _\n\
           val a = app(5) + (new N(1))(2) + cur(1)(2) + fn(1)(2) + List(1, 2)(1) + Map(1 -> 2)(1)\n",
            "class J\ngiven Conversion[J, Int => Int] = _ => _ + 1\nval j = new J\nval a = j(3) + \"abc\"(1)\n",
            "case class F(value: Int => Int)\nobject F { given Conversion[F, Int => Int] = _.value }\n\
           val f = F(_ + 1)\nval a = f(2)\n",
        ],
    );
}

/// A named argument no parameter left takes is an error without a code at the argument (#1252),
/// as is a summoned mirror whose expected type asks for other element types (#1246); one an
/// extension of the qualifier's companion takes is typed.
#[test]
fn named_arguments_without_a_parameter_and_mirrors_of_other_elements() {
    let lone = "class Lone { def m(x: Int): String = \"m\" }\nval a = new Lone().m(q = 3)\n";
    let twice = "def n(x: Int, y: Int): Int = x + y\nval a = n(1, x = 2)\n";
    check_codes(&[(lone, &[(0, "= 3")]), (twice, &[(0, "= 2")])]);
    let mirror = "import scala.deriving.Mirror\ncase class Foo(x: Int, s: String)\n\
                  val m = summon[Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, Int) }]\n";
    let viewed = "class L { def m(x: Int): String = \"m\" }\nobject L { extension (l: L) def m(q: Int): String = \"e\" }\n\
                  val a = new L().m(q = 3)\n";
    check(
        &[
            (lone, "method m in class Lone: (x: Int): String does not have a parameter q"),
            (twice, "parameter x of method n: (x: Int, y: Int): Int is already instantiated"),
            (mirror, "MirroredElemTypes mismatch, expected: (Int, String), found:  = (Int, Int)."),
        ],
        &[viewed],
    );
}

/// An extension method `apply` in scope that does not take the applied value leaves it to a view,
/// an extension method in its implicit scope or `applyDynamic`.
#[test]
fn applications_beside_an_unrelated_extension_apply() {
    let unrelated = "import scala.language.dynamics\nclass N(val k: Int)\n\
         extension (n: N) def apply(m: Int): Int = n.k + m\n";
    let accepted = [
        "class J\ngiven Conversion[J, Int => Int] = _ => _ + 1\nval j = new J\nval a = j(3)\n",
        "val a: Char = \"abc\"(1)\nval b = new N(1)(2)\n",
        "class O(val s: String)\nobject O { extension (o: O) def apply(i: Int): Int = i }\nval a = (new O(\"a\"))(1)\n",
        "class D extends Dynamic { def applyDynamic(n: String)(a: Int*): Int = a.sum }\nval a = (new D)(1, 2)\n",
    ]
    .map(|text| format!("{unrelated}{text}"));
    check(&[], &accepted.each_ref().map(String::as_str));
    check_codes(&[(
        "class N\nclass J\nextension (n: N) def apply(m: Int): Int = m\nval a = (new N)(\"a\")\n",
        &[(7, "\"a\"")],
    )]);
}

/// An extension method in scope named as an inaccessible member, but not taking its qualifier,
/// leaves the selection to `selectDynamic` or a view, else it is E173.
#[test]
fn inaccessible_members_beside_an_unrelated_extension() {
    let unrelated = "import scala.language.dynamics\nclass N\nextension (n: N) def m: Int = 1\n";
    let accepted = [
        "class D extends Dynamic { private val m = 1; def selectDynamic(s: String): String = s }\n\
         val a: String = (new D).m\nval b = (new D).m\n",
        "class P { private val m = 1 }\nclass Q { def m: String = \"\" }\n\
         given Conversion[P, Q] = _ => new Q\nval a = (new P).m\nval b: String = (new P).m\n",
    ]
    .map(|text| format!("{unrelated}{text}"));
    check(&[], &accepted.each_ref().map(String::as_str));
    check_codes(&[(
        "class N\nclass P { private val m = 1 }\nextension (n: N) def m: Int = 1\nval a = (new P).m\n",
        &[(173, "m\n")],
    )]);
}

/// Each error of a method body is reported where it is found, as dotty reports E171 at 4:5 and
/// 5:5 for both calls `f()`, not only the first.
#[test]
fn every_error_of_a_body_is_reported() {
    if universe().is_none() {
        return;
    }
    let text = "object A:\n  def f(x: Int): Int = x\n  def g: Unit =\n    f()\n    f()\n";
    let Some(Err(Fallback::Errors(d))) = typed(text) else { panic!("{text}: not rejected") };
    let errors: Vec<_> = d.unique().iter().map(|d| (d.id.map(|i| i.code.number()), d.offset)).collect();
    assert_eq!(errors, [(Some(171), Some(56)), (Some(171), Some(64))]);
}

/// A mismatch in a GADT case (E007 at both cases), a missing given whose failed candidate is not
/// shown followed by a mismatch (E172, E007), and members of types that are no class types (E008)
/// or `Nothing` (E007 at the qualifier) are reported, not refused.
#[test]
fn mismatches_in_cases_missing_givens_and_members_of_any_type_are_errors() {
    if universe().is_none() {
        return;
    }
    let gadt = "enum E[T]:\n  case I extends E[Int]\n  case S extends E[String]\n\
                def f[T](e: E[T]): T = e match\n  case E.I => \"a\"\n  case E.S => \"b\"\n";
    assert_eq!(error_codes(gadt), [(Some(7), gadt.find("\"a\""))]);

    let given = "trait Bar\ntrait Baz\ntrait Sc[T]\nobject Sc {\n  given b[T](using Baz, Bar): Sc[T] = ???\n}\n\
                 object M {\n  val m = summon[Sc[String]]\n  val n: Int = \"\"\n}\n";
    let end = given.find("ring]]").map(|i| i + 6);
    assert_eq!(error_codes(given), [(Some(172), end), (Some(7), given.find("\"\""))]);

    for (tpe, code, at) in [
        ("Int | String", 8, 2),
        ("(Int, Int)", 8, 2),
        ("(foo: Int, b: String) & (b: String, foo: Int)", 8, 2),
        ("scala.reflect.Selectable", 8, 2),
        ("Nothing", 7, 0),
    ] {
        let text = format!("def f(x: {tpe}) = x.foo\n");
        let found = text.find("x.foo").map(|i| i + at);
        assert_eq!(error_codes(&text), [(Some(code), found)], "{text}");
    }
}

/// An operation of `compiletime.ops` the typer does not evaluate is refused, not reported as an
/// error, where dotty accepts the program; a member only the bound of an applied opaque type
/// declares is found.
#[test]
fn types_the_typer_does_not_evaluate_are_refused() {
    let opaque = "object O:\n  opaque type P[S] <: S = S\n  object P:\n    \
                  implicit class Sel[S](private val f: P[S]) extends Selectable:\n      \
                  def applyDynamic(name: String)(): Any = 1\n\
                  def f(p: O.P[AnyRef { def boom(): Int }]) = p.boom()\n";
    let mult = "import scala.compiletime.ops.int.*\nobject T:\n  val a: Int = 5\n  \
                def mult(x: Int, y: Int): x.type * y.type = (x * y).asInstanceOf\n  \
                val b: a.type * a.type * a.type = mult(mult(a, a), a)\n";
    check(&[(mult, "unsupported adaptation dotty may make")], &[opaque]);
}

/// A mismatch with a match type whose cases apply its alias twice each is decided without expanding
/// them (dotty's `i19445.scala` of `tests/neg`).
#[test]
fn mismatches_with_recursive_match_types() {
    let text = "trait Foo:\n  case class Bar[A](value: A)\nobject FooBar extends Foo\nobject BarFoo extends Foo\n\
                object Test:\n  type U[Xs] = Xs match\n    case EmptyTuple => Xs\n    case x *: xs => U[x] *: U[xs]\n    \
                case BarFoo.Bar[x] => U[x]\n  val x: Int = ??? : U[FooBar.Bar[Int]]\n";
    check(&[(text, "unsupported match type that may reduce")], &[]);
}

/// `using` arguments for some parameters only do not select an overloaded alternative (E134), as
/// those for all, or all without a default, do.
#[test]
fn overloads_take_using_arguments_for_every_parameter() {
    let call = |clause: &str, args: &str| {
        format!(
            "object O:\n  def g({clause}): String = j * i\n  def g(x: Boolean): String = \"b\"\n\
             def f(using Int) = O.g(using {args})\n"
        )
    };
    let no_size = "no alternative with that many arguments";
    check(
        &[
            (&call("using i: Int, j: String", "j = \"a\""), no_size),
            (&call("implicit i: Int, j: String", "j = \"a\""), no_size),
        ],
        &[
            &call("using i: Int, j: String", "1, \"a\""),
            &call("implicit i: Int, j: String", "1, \"a\""),
            &call("implicit i: Int, j: String = \"d\"", "1"),
        ],
    );
}

/// `ToString`, `IsConst`, `==` and `!=` of `compiletime.ops.any` fold on constants, `IsConst` also
/// on class types, and stay for a type parameter.
#[test]
fn operations_of_ops_any_fold() {
    let any = |text: &str| format!("import scala.compiletime.ops.any.*\n{text}\n");
    check(
        &[
            (&any("val a: ToString[1] = \"2\""), "Required: (\"1\" : String)"),
            (&any("val a: IsConst[Int] = true"), "Required: (false : Boolean)"),
            (&any("def f[T]: IsConst[T] = true"), ""),
        ],
        &[
            &any("val a: ToString[1] = \"1\""),
            &any("val a: ToString[1L] = \"1\""),
            &any("val a: IsConst[1] = true"),
            &any("val a = summon[IsConst[1] =:= true]"),
            &any("val a = summon[IsConst[Int] =:= false]"),
            &any("type E[A, B] = A == B\nval a: E[\"a\", \"a\"] = true"),
        ],
    );
}

/// `NamedTuple.From[f.type]` is the fields of the case class of a local value `f`, and stays for a
/// parameter `f` (E007).
#[test]
fn named_tuples_from_a_value_of_a_case_class() {
    let from = |f: &str, body: &str| {
        format!(
            "import NamedTuple.From\ncase class Foo[+T](elem: T)\ntrait Base[M[_]]:\n  \
             def dep(foo: Foo[Any]): M[foo.type]\ndef run(b: Base[From]{f}): Any =\n  {body}\
             val nt: (elem: Int) = b.dep(f)\n  nt\n"
        )
    };
    let value = from("", "val f: Foo[Int] = Foo(elem = 1)\n  ");
    check(&[(&from(", f: Foo[Int]", ""), PLAIN_MISMATCH)], &[&value]);
}

/// The codes and offsets of the errors of `text`, which typing rejects.
fn error_codes(text: &str) -> Vec<(Option<u16>, Option<usize>)> {
    let Some(Err(Fallback::Errors(d))) = typed(text) else { panic!("{text}: not rejected") };
    d.unique().iter().map(|d| (d.id.map(|i| i.code.number()), d.offset.map(|o| o as usize))).collect()
}

/// The arguments of a call whose function is erroneous are typed for their errors (#1291): E172
/// at both `sh(new Plain)`, E006 and E008 with the E172 of their argument; not the body of a
/// function value without a parameter type, which dotty leaves without errors there, nor those
/// of a call of a definition of an erroneous type; an argument the typer refuses leaves the
/// program with its errors, not refused.
#[test]
fn arguments_of_erroneous_functions_report_their_errors() {
    if universe().is_none() {
        return;
    }
    let prelude = "trait Sh[A]\nclass Plain\nclass Wrap:\n  def c(x: Int)(y: Int): Int = x + y\n\
                   def sh[A](a: A)(using Sh[A]): Int = 1\n";
    let curried = format!("{prelude}def m = Wrap().c(sh(new Plain))(sh(new Plain))\n");
    let ends: Vec<_> = curried.match_indices("Plain))").map(|(i, _)| Some(i + 6)).collect();
    assert_eq!(error_codes(&curried), [(Some(172), ends[0]), (Some(172), ends[1])]);

    let missing =
        format!("{prelude}def m = nope(sh(new Plain))\ndef n = Wrap().d(sh(new Plain), x => undefinedZ)\n");
    let ends: Vec<_> = missing.match_indices("Plain)").map(|(i, _)| Some(i + 6)).collect();
    let errors = error_codes(&missing);
    assert_eq!(errors.iter().map(|e| e.0).collect::<Vec<_>>(), [Some(6), Some(172), Some(8), Some(172)]);
    assert_eq!((errors[1].1, errors[3].1), (ends[0], ends[1]));

    let sequence = "val s = \"s\"\ndef m = nope(s*)\n";
    assert_eq!(error_codes(sequence), [(Some(6), sequence.find("nope"))]);

    let erroneous_def = format!("{prelude}def b = undefinedZ\ndef m = b(sh(new Plain))\n");
    assert_eq!(error_codes(&erroneous_def), [(Some(6), erroneous_def.find("undefinedZ"))]);

    let refused_arg =
        "class P:\n  type B = Undef.L[Unit]\n  var b: B | Null = null\n  def m = nope(b.asInstanceOf[B])\n";
    assert_eq!(
        error_codes(refused_arg),
        [(Some(6), refused_arg.find("Undef")), (Some(6), refused_arg.find("nope"))]
    );
}

/// A member no conversion or extension gives (E008, dotty's `i1640.scala` at 3:15), an unbound
/// function of an application (E006) and overloaded inaccessible members (E173) are reported as
/// dotty reports them, not refused.
#[test]
fn members_and_names_not_found_or_inaccessible_are_errors() {
    if universe().is_none() {
        return;
    }
    let member = "object Test extends App {\n  List(1, 2, 3) map (_ match { case x => x + 1 })\n  List((1, 2)) x (_ match { case (x, z) => x + z })\n}\n";
    let at = member.find("List((").unwrap();
    assert_eq!(error_codes(member), [(Some(8), Some(at + 13))]);
    let name = "object A:\n  def g: Int = f(1) + missing\n";
    assert_eq!(error_codes(name), [(Some(6), name.find("f(1)"))]);
    let access = "object B:\n  private def p(x: Int): Int = x\n  private def p(x: String): Int = 1\nobject C:\n  def q: Int = B.p(1)\n";
    assert_eq!(error_codes(access), [(Some(173), access.find("p(1)"))]);
    let got = outcome(access).unwrap_err();
    assert!(got.starts_with("none of the overloaded alternatives named p can be accessed"), "{got}");
}

/// A type lambda alias of a match type applied to a skolem in an inferred type reduces with the
/// skolem's type as its scrutinee, as `Tuple.Union` in `toList` on a value that is not a path
/// (#794, `16583.scala` of dotty's `tests/pos`).
#[test]
fn match_aliases_of_skolems_in_inferred_types() {
    let union = "def mk[X <: Tuple](x: X): X = x
        def a[X <: Tuple](x: X): Tuple.Union[X] = { val n = mk[X](x).toList; n.head }";
    let labels = "import scala.deriving.Mirror
        import scala.compiletime.constValueTuple
        inline def names[A](using m: Mirror.Of[A]): List[String] = inline m match
          case s: Mirror.SumOf[A] => constValueTuple[s.MirroredElemLabels].toList.map(_.toString)";
    let substituted = "import scala.compiletime.constValueTuple
        inline def labels[Labels <: Tuple](using ev: Tuple.Union[Labels] <:< String): List[String] =
          val tmp = constValueTuple[Labels].toList
          ev.substituteCo(tmp)";
    check(&[], &[union, labels, substituted]);
}

/// An alias applied to a skolem at a contravariant position of an inferred type becomes
/// `Nothing & Any`, inside an invariant class argument the wildcard `?` (#797).
#[test]
fn alias_applications_of_skolems_at_contravariant_and_invariant_positions() {
    let contravariant = "def mk[X](x: X): X = x
        def fc(x: Tuple): Tuple.Union[x.type] => Unit = ???
        def m[X <: (Int, String)](x: X) = fc(mk[X](x))";
    let invariant = "def mk[X](x: X): X = x
        def fa(x: Tuple): Array[Tuple.Union[x.type]] = ???
        def n[X <: (Int, String)](x: X) = fa(mk[X](x))";
    let class = "def mk[X](x: X): X = x
        def fq(x: Any): Array[x.type] => Unit = ???
        def q(i: Int) = fq(mk(i))";
    check(&[], &[contravariant, invariant, class]);
}

/// A skolem in a method of a refinement of an inferred type, also one of a dependent function
/// type's result, and type variables of a pattern bounded at invariant positions are
/// approximated.
#[test]
fn skolems_and_pattern_variables_at_any_position_are_approximated() {
    let skolem = "def mk[X](x: X): X = x
        def fr(x: Any): reflect.Selectable { def m(y: x.type): Int } = ???
        def r(i: Int) = fr(mk(i))";
    let dependent = "trait T { type X; def x: X }
        class R { def m(y: T): Any = y.x }
        def g: (x: T) => R { def m(y: T): x.X | y.X } = ???
        class I extends T { type X = Int; def x = 1 }
        def f = { val r = g(I()); r.m(I()) }";
    let pattern = "class Con[-T]
        class Box[T]
        class C[A <: Con[Box[B] & String], B]
        class D[A <: Box[Box[B] | Int], B]
        def f(x: Any) = x match
          case _: C[a, b] => 1
          case _: D[a, b] => 2
          case _ => 3";
    check(&[], &[skolem, dependent, pattern]);
}

/// A type variable that occurs as a method parameter of a refinement occurs contravariantly and is
/// maximized.
#[test]
fn a_type_variable_in_a_refinement_is_instantiated_by_its_variance() {
    let maximized = "def con[X](x: X): { def put(y: X): String } = ???
        def f = { val r = con(1); val s: { def put(y: Any): String } = r; 1 }";
    check(&[], &[maximized]);
}

#[test]
fn local_class_vars_in_the_type_of_a_block() {
    check(
        &[(
            "import scala.language.reflectiveCalls
trait Foo
def f: Int =
  val x = new Foo { var i: Int = 0 }
  x.i\n",
            "value i is not a member of Foo",
        )],
        &[
            "trait Foo extends reflect.Selectable
def f: Unit =
  val x = new Foo { var i: Int = 0 }
  x.i = 1\n",
            "trait Foo extends reflect.Selectable
def f: Int =
  val x = new Foo { var i: Int = 0 }
  x.i\n",
            "trait Foo extends reflect.Selectable
def f: Int =
  val x = new Foo { val i: Int = 0 }
  x.i\n",
        ],
    );
}

#[test]
fn local_class_through_a_higher_kinded_type_variable() {
    check(
        &[(
            "def pipe[A, B](a: A)(f: A => B): B = f(a)
def same[CC[X] <: Iterable[X], T](xs: CC[T]): CC[T] = xs
def p2 =
  val s = pipe(0) { _ =>
    class L(val i: Int)
    same(List(new L(1)))
  }
  s.head.i\n",
            "value i is not a member of Object",
        )],
        &[],
    );
}

#[test]
fn type_checks_of_code_that_is_not_a_constant_string() {
    check(
        &[(
            "import scala.compiletime.testing.typeChecks
def g(x: String): Boolean = typeChecks(x)\n",
            "argument to compileError must be a statically known String but was: x",
        )],
        &["import scala.compiletime.testing.typeChecks
def g(): Boolean =
  val x = \"1\"
  typeChecks(x)\n"],
    );
}

/// `il(1)` of an inline method without parameters fails with E050; `ti(3)` of a transparent one,
/// whose expansion dotty applies, does not.
#[test]
fn applied_parameterless_inline_methods() {
    if universe().is_none() {
        return;
    }
    let defs = "class Box(val n: Int)
object D:
  inline def il: Box = new Box(1)
  transparent inline def ti: Any = (x: Int) => x * 2\n";
    let il = outcome(&format!("{defs}def f = D.il(1)\n"));
    assert_eq!(il, Err("method il in object D does not take parameters".into()));
    let ti = outcome(&format!("{defs}def f = D.ti(3)\n"));
    assert!(ti.as_ref().is_ok() || ti.as_ref().is_err_and(|e| e.starts_with("unsupported ")), "{ti:?}");
}

#[test]
fn require_const_of_one_inlined_argument_reports_once() {
    if universe().is_none() {
        return;
    }
    let text = "inline def tr(inline key: String): String =
  scala.compiletime.requireConst(key)
  key
def f(k: String) = tr(k) + tr(k + \"y\")\n";
    assert_eq!(outcome(text), Err("expected a constant value but found: k".into()));
}

#[test]
fn structural_members_of_local_values_aliasing_paths_in_the_type_of_a_block() {
    check(
        &[],
        &[
            "trait Foo extends reflect.Selectable
val y = new Foo { val i: Int = 7 }
def f =
  val x: y.type = y
  x.i\n",
            "trait Foo extends reflect.Selectable
val y = new Foo { val i: Int = 7 }
def f =
  val x = new Foo { val z: y.type = y }
  x.z\n",
        ],
    );
}

#[test]
fn members_implemented_with_dependent_parameters() {
    check(
        &[],
        &["trait A {
  type D >: Null <: C
  def foo(d: D)(d2: d.type): Unit
  trait C
}
object B extends A {
  class D extends C
  def foo(d: D)(d2: d.type): Unit = ()
}\n"],
    );
}

#[test]
fn overriding_results_of_parameter_singleton_types() {
    check(
        &[],
        &["object I extends (Int => Int) {
  def apply(i: Int): i.type = i
}\n"],
    );
}

#[test]
fn methods_with_stable_results_through_a_variable_are_not_stable() {
    check(
        &[(
            "class C { def me: this.type = this }
var v: C = new C
def f = { val a: v.me.type = v.me; a }\n",
            "unsupported singleton type of an unstable reference",
        )],
        &["class C { def me: this.type = this }
val v: C = new C
def f = { val a: v.me.type = v.me; a }\n"],
    );
}

#[test]
fn var_parameters_of_library_classes_are_not_stable() {
    check(
        &[(
            "import java.io.{FilterInputStream, InputStream}
class Peek(s: InputStream) extends FilterInputStream(s) { def f = { val i: this.in.type = in; i } }\n",
            "unsupported singleton type of an unstable reference",
        )],
        &["import java.io.{FilterInputStream, InputStream}
class Peek(s: InputStream) extends FilterInputStream(s) {
  def f = { val l = Left(1); val v: l.value.type = l.value; v }
}\n"],
    );
}

#[test]
fn exports_through_methods_with_stable_results() {
    check(
        &[(
            "object N { val k = 3 }
object A { def M = N }
object B { export A.M.k }\n",
            "import prefix is not a pure expression",
        )],
        &["object N { val k = 3 }
object A { val M = N }
object B { export A.M.k }\n"],
    );
}

/// The alias `[X] =>> Array[X]` is no member `G[+X]`, `[X] =>> List[X]` is.
#[test]
fn refinement_members_conform_by_the_variances_they_declare() {
    check(
        &[(
            "object O { def v: { type G[+X] <: Any } = new { type G[X] = Array[X] } }\n",
            "does not conform to the required type",
        )],
        &["object O {
  def w: { type G[+X] <: Seq[X] } = new { type G[X] = List[X] }
  def c: { type G[-X] <: X => Any } = new { type G[-X] = X => Any }
}\n"],
    );
}

/// The refinements of both sides of an intersection conform together to one refinement.
#[test]
fn an_intersection_s_refinements_conform_together() {
    let program = |result: &str| {
        format!(
            "trait R {{ type T; def w: AnyRef }}\nobject O {{\n  \
             def f(x: R {{ type T <: String; def w: List[Any] }} & R {{ type T <: Seq[Int]; def w: Seq[Int] }}): \
             R {{ {result} }} = x\n}}\n"
        )
    };
    check(
        &[
            (&program("type T <: String & List[Int]"), "Required: R{type T <: String & List[Int]}"),
            (&program("def w: Vector[Any]"), "Required: R{def w: Vector[Any]}"),
        ],
        &[&program("type T <: String & Seq[Int]; def w: List[Any] & Seq[Int]")],
    );
}

#[test]
fn pattern_bounds_map_wildcard_arguments_at_the_outer_variance() {
    check(
        &[(
            "trait Con[-X]:
  def take(x: X): String
trait T3[A <: Con[? >: B], B]:
  def a: A
  def b: B
def f(x: Any, y: T3[?, ?]): String = x match
  case x: T3[a, b] => x.a.take(y.b)
  case _ => \"none\"\n",
            "Found:    y.B\nRequired: X",
        )],
        &["class Box[X](val x: X)
trait W[A <: Box[? <: B], B <: Box[Int]]:
  def a: A
def f(x: Any): Int = x match
  case x: W[a, b] => x.a.x.x
  case _ => 0\n"],
    );
}

#[test]
fn typed_patterns_bound_by_upper_bounded_wildcards_but_at_contravariant_parameters() {
    check(
        &[
            (
                "trait Contra[-T]
final case class CC[T](v: T) extends Contra[T]
def get(x: Contra[? <: String]): String = x match
  case c: CC[t] => c.v
  case _ => \"\"\n",
                "Found:    (c.v : t)\nRequired: String",
            ),
            (
                "def nested[K](m: java.util.Map[? <: java.util.List[? <: K], ?]): K = m match
  case h: java.util.HashMap[l, v] => h.keySet().iterator().next().get(0)
  case _ => ???\n",
                "member",
            ),
        ],
        &[
            "class Inv[T](val v: T)
class SubInv[T](v: T) extends Inv[T](v)
def inv[K](x: Inv[? <: K]): K = x match
  case s: SubInv[t] => s.v
  case o => o.v\n",
            "def head[K](x: List[? <: K]): Option[K] = x match
  case c: ::[t] => Some(c.head)
  case _ => None\n",
            "def size[K, V](m: java.util.Map[? <: K, ? <: V]): Option[K] = m match
  case h: java.util.HashMap[k, v] => Some(h.keySet().iterator().next())
  case _ => None\n",
        ],
    );
}

#[test]
fn typed_pattern_wildcards_bounded_by_their_declared_bound_are_no_aliases() {
    let classes = "import scala.reflect.ClassTag
trait R[V]
trait T[V <: AnyRef] extends R[V]
trait U[V] extends R[V]
trait W[V <: CharSequence] extends R[V]\n";
    let declared = format!(
        "{classes}def f(x: R[AnyRef]): String = x match
  case t: T[v] => summon[ClassTag[v]].toString
  case _ => \"\"\n"
    );
    let unbounded = format!(
        "{classes}def f(x: R[AnyRef]): String = x match
  case t: U[v] => summon[ClassTag[v]].toString
  case _ => \"\"\n"
    );
    let same = format!(
        "{classes}def f(x: R[CharSequence]): String = x match
  case t: W[v] => summon[ClassTag[v]].toString
  case _ => \"\"\n"
    );
    check(&[(&declared, "No ClassTag available for v")], &[&unbounded, &same]);
}

#[test]
fn java_methods_implemented_with_object_for_any() {
    check(
        &[],
        &["class S[A] extends java.util.AbstractSet[A] {
  override def contains(o: Object) = false
  def size = 0
  def iterator: java.util.Iterator[A] = ???
}\n"],
    );
}

#[test]
fn implementations_with_other_clauses_access_or_java_parameters() {
    let incompatible = "has incompatible type";
    check(
        &[
            (
                "trait A { def f(using x: Int): Int }\nclass B extends A { def f(x: Int): Int = x }\n",
                incompatible,
            ),
            (
                "trait A { def f(implicit x: Int): Int }\nclass B extends A { def f(x: Int): Int = x }\n",
                incompatible,
            ),
            ("trait A { def f[D[X]]: Int }\nclass B extends A { def f[D[+X]]: Int = 1 }\n", incompatible),
            (
                "class Q[T](t: T) {
  def m[E](x: E): T = {
    val q: Q[E] = new Q[E](x) { override def m[E2](y: E2): E2 = y }
    t
  }
}\n",
                incompatible,
            ),
            (
                "trait A { def f: Int }\nclass P { protected def f: Int = 1 }\nclass B extends P with A\n",
                "has weaker access privileges; it should be public",
            ),
            (
                "class C extends Comparable[Any] { def compareTo(o: Object): Int = 7 }\n",
                "class C needs to be abstract",
            ),
            (
                "trait TB { def f[A <: AnyRef](x: A): A }\nclass C extends TB { def f[A <: String](x: A): A = x }\n",
                "class C needs to be abstract",
            ),
        ],
        &[
            "trait A { def f(using x: Int): Int }\nclass B extends A { def f(using x: Int): Int = x }\n",
            "trait A { def f(x: Int): Int }\nclass B extends A { def f(using x: Int): Int = x }\n",
            "trait A { def f[D[+X]]: Int }\nclass B extends A { def f[D[X]]: Int = 3 }\n",
            "trait A { def f: Int }\nclass P { def f: Int = 4 }\nclass B extends P with A\n",
            "trait A { protected def f: Int }\nclass P { protected def f: Int = 5 }\nclass B extends P with A { def g = f }\n",
            "trait A { def f(x: Int*): Int }\nclass B extends A { def f(x: Seq[Int]): Int = x.sum }\n",
            "class C extends Comparable[String] { def compareTo(o: String): Int = 7 }\n",
            "abstract class L[+T] { def append[E >: T](that: => L[E]): L[E] }
class Push[+T] extends L[T] {
  override def append[E >: T](that: => L[E]): L[E] =
    new Push[E] { override def append[E2 >: E](that2: => L[E2]): L[E2] = that2 }
}\n",
            "trait Cmp[T <: Cmp[T]] { this: T =>
  def < (that: T): Boolean
  def > (that: T): Boolean = that < this
}
class A(val x: String) extends Cmp[A] { def < (that: A) = this.x < that.x }\n",
            "class P {
  def m[E <: Comparable[E]](x: E): Int = {
    val q = new P { override def m[E2 <: Comparable[E2]](x: E2): Int = 2 }
    1
  }
}\n",
        ],
    );
}

#[test]
fn overrides_with_weaker_access_or_of_val_parameters() {
    let weaker = "has weaker access privileges; it should be";
    let protected = "it should be at least protected";
    check(
        &[
            (
                "class A { protected def f: Int = 1 }\nabstract class B extends A { override def f: Int }\n",
                weaker,
            ),
            (
                "trait Y { override def clone(): AnyRef }\n",
                "is abstract,\nand is therefore overridden by concrete",
            ),
            (
                "object X {
  def m: Int = {
    trait C { protected[C] def f: Int }
    object C { class C2 extends C { protected[C] def f: Int = 42 } }
    1
  }
}\n",
                protected,
            ),
            (
                "import scala.language.experimental.modularity
import scala.language.future
trait Gen:
  private[Gen] val x: Any = ()
trait Year2 extends (Gen { val x: Int })\n",
                weaker,
            ),
            (
                "import scala.language.future
class A(val x: Int)
class E extends A(1) { override val x = 2 }\n",
                "cannot override val parameter value x in class A",
            ),
            (
                "import scala.language.future
trait U { def y: Int }
class C(val y: Int)
class D extends C(1) with U { override val y: Int = 3 }\n",
                "cannot override val parameter value y in class C",
            ),
            (
                "import scala.language.future
class A(val x: Int)
class D(override val x: Int) extends C(x)
class C(x: Int) extends A(x + 1)\n",
                "cannot override val parameter value x in class A",
            ),
            (
                "import scala.language.future
class A(val x: Int)
class C(x: Int) extends A(0) { def g = x }
class D(override val x: Int) extends C(x)\n",
                "cannot override val parameter value x in class A",
            ),
        ],
        &[
            "import scala.language.future
class D(override val x: Int) extends C(x)
class C(x: Int) extends A(x)
class A(val x: Int)\n",
            "object X {
  trait C { protected[C] def f: Int }
  object C { class C2 extends C { protected[C] def f: Int = 42 } }
}\n",
            "import scala.language.future
class A(val x: Int)
class B(override val x: Int) extends A(x)
class C(x: Int) extends A(x)
class D(override val x: Int) extends C(x)
class F(override val x: Int) extends A(0)\n",
        ],
    );
}

#[test]
fn bridges_clashing_with_their_member() {
    let clash = "clashes with definition of the member itself";
    check(
        &[
            (
                "class X(val underlying: Object) extends AnyVal
trait Producer[T] { def produce: T }
class XProducer extends Producer[X] { def produce = new X(null) }\n",
                clash,
            ),
            (
                "class Arr[T](private val underlying: scala.Array[T]) extends AnyVal
abstract class S[+Repr] { def f(): Repr }
class Ops[A](val xs: Arr[A]) extends S[Arr[A]] { def f(): Arr[A] = xs }\n",
                clash,
            ),
            (
                "class V(val o: Any) extends AnyVal
object O extends Ordering[V] { def compare(a: V, b: V): Int = 0 }\n",
                "which overrides method compare(x: T, y: T): Int in trait Ordering",
            ),
            (
                "class X(val u: Object) extends AnyVal
trait P[T] { def get: T }
trait PX extends P[X] { def get: X = new X(null) }
class R extends PX\n",
                "bridge generated for member method get: X in trait PX",
            ),
            (
                "class X(val u: Object) extends AnyVal
trait A { def f(x: X): Unit }
trait B[T] { def f(x: T): Unit = () }
class C extends A with B[X]\n",
                "which overrides method f(x: X): Unit in trait A",
            ),
            (
                "class X(val u: Object) extends AnyVal
trait A { def f(x: X): Unit }
trait B[T] { def f(x: T): Unit = () }
class S extends B[X]
class C extends S with A\n",
                "which overrides method f(x: X): Unit in trait A",
            ),
        ],
        &[
            "class X(val underlying: Int) extends AnyVal
trait Producer[T] { def produce: T }
class XProducer extends Producer[X] { def produce = new X(1) }\n",
            "class X(val underlying: Object) extends AnyVal
trait Producer[T] { def produce: T }
trait XProducer extends Producer[X] { def produce = new X(null) }\n",
        ],
    );
}

#[test]
fn forwarders_and_members_of_any_clashing_after_erasure() {
    let defined = "Name clash between defined and inherited member";
    check(
        &[
            (
                "import annotation.varargs
trait C { @varargs def v(i: Int*) = () }
class D extends C { def v(i: Array[Int]) = () }\n",
                defined,
            ),
            ("trait S { def equals[T >: Boolean <: Boolean](obj: Any): T }\n", defined),
            (
                "//> using options -experimental
import scala.annotation.unroll
class Foo {
  final def foo(x: Int, @unroll y: Int = 0) = x + y
  def foo(x: Int) = -1
}\n",
                "Unrolled method foo clashes with existing declaration.",
            ),
        ],
        &[
            "import annotation.varargs
trait C { @varargs def v(i: Int*) = () }
class D extends C { override def v(i: Int*) = (); def v(i: Array[String]) = () }\n",
            "class A { override def toString = \"a\"; override def hashCode = 1; override def equals(o: Any) = false }
trait B { override def toString: String = \"b\"; def getClass(x: Int): Int = x }
class C extends B { override def toString(): String = \"c\" }\n",
            "//> using options -experimental
import scala.annotation.unroll
class Foo { final def foo(x: Int, @unroll y: Int = 0) = x + y; def foo(x: String) = -1 }\n",
        ],
    );
}

#[test]
fn inherited_methods_clashing_after_erasure_are_reported() {
    let clash = "Name clash between inherited members";
    check(
        &[
            (
                "class Base\nclass Sub extends Base\ntrait A[+T] { def get(f: T => Boolean): Unit = {} }\n\
                 trait B extends A[Base] { override def get(f: Base => Boolean): Unit = () }\nclass C extends B with A[Sub]\n",
                clash,
            ),
            (
                "class A { def compareTo(o: Any): Int = 0 }\nclass B extends A with Comparable[B] { def compareTo(b: B): Int = 0 }\n",
                clash,
            ),
            (
                "class Foo\ntrait One[X] { def concat(suffix: Int): X = ??? }\ntrait Two[Y] { def concat[Dummy](suffix: Int): Y = ??? }\n\
                 class Bar1 extends One[Foo]\nclass Bar2 extends Bar1 with Two[Foo]\n",
                clash,
            ),
        ],
        &[
            "trait A[T] { def get(x: T): Unit = () }\ntrait B extends A[Int] { override def get(x: Int): Unit = () }\nclass C extends B with A[Int]\n",
            "trait A[T] { def f(x: T): Int = 0 }\ntrait B[T] { def f(x: T): Int }\nclass C extends A[Int] with B[Int]\n",
        ],
    );
}

#[test]
fn methods_clashing_after_erasure_with_java_generic_members() {
    let clash = "Name clash between defined and inherited member";
    check(
        &[
            (
                "class C extends Comparable[String] {
  def compareTo(o: String): Int = 0
  def compareTo(o: Object): Int = 1
}\n",
                clash,
            ),
            ("class L extends java.util.ArrayList[String] { def add(o: Object): Boolean = false }\n", clash),
        ],
        &[
            "class L extends java.util.ArrayList[String] { override def add(o: String): Boolean = false }\n",
            "abstract class C1[E] extends java.util.Collection[E] {
  override def toArray[T](a: Array[T & Object]): Array[T & Object] = ???
}
abstract class C2[E] extends java.util.Collection[E] {
  override def toArray[T <: Object](a: Array[T]): Array[T] = ???
}\n",
        ],
    );
}

#[test]
fn opaque_types_implementing_abstract_types_of_overridden_methods_do_not_clash() {
    check(
        &[],
        &[
            "trait Api {
  type Label[T]
  protected def enter[T](body: Label[T] => T): T
  def run[T](body: Label[T] => T): T = enter(body)
}
object single extends Api {
  opaque type Label[T] = Long
  def enter[T](body: this.Label[T] => T): T = body(7L)
}\n",
            "trait Api {
  type Label
  protected def enter(body: Label => Int): Int
}
object single extends Api {
  opaque type Label = Long
  def enter(body: Label => Int): Int = body(7L)
}\n",
        ],
    );
}

#[test]
fn classes_with_self_types_implemented_and_instantiated() {
    check(
        &[("trait T\nclass C { self: T => }\ndef f = new C\n", "not conforming to its self type")],
        &["trait Graph {
  type Node <: NodeIntf
  trait NodeIntf { def connectWith(node: Node): Int }
}
abstract class DirectedGraph extends Graph {
  class NodeImpl extends NodeIntf { self: Node =>
    def connectWith(node: Node): Int = 1
  }
}
class ConcreteGraph extends DirectedGraph {
  type Node = NodeImpl
  def newNode: Node = new NodeImpl
}\n"],
    );
}

/// Of several conflicting inherited members, E164 names the one the nearest base class declares
/// first (#1395), also where that is declared later in the other class or has overloads.
#[test]
fn the_first_conflicting_inherited_member_is_reported() {
    check(
        &[
            (
                "trait A { def h: Int = 1; def g: Int = 1; def f: Int = 1; def i: Int = 1; def b: Int = 1; def a: Int = 1 }
trait B { def a: Int = 2; def b: Int = 2; def i: Int = 2; def h: Int = 2; def g: Int = 2; def f: Int = 2 }
class C extends A with B\n",
                "method a in trait A  and\n  method a in trait B",
            ),
            (
                "trait A { def f(x: Int): Int = 1; def f(x: String): Int = 1; def g: Int = 1; def f(x: Char): Int = 1 }
trait B { def g: Int = 2; def f(x: Char): Int = 2; def f(x: Int): Int = 2; def f(x: String): Int = 2 }
class C extends A with B\n",
                "method g in trait A  and\n  method g in trait B",
            ),
            (
                "trait A { def f(x: Int): Int = 1; def f(x: String): Int = 1; def f(x: Char): Int = 1 }
trait B { def f(x: Char): Int = 2; def f(x: Int): Int = 2; def f(x: String): Int = 2 }
class C extends A with B\n",
                "of type (x: Char): Int",
            ),
        ],
        &[],
    );
}

#[test]
fn overrides_through_self_types_default_getters_and_unchecked_override() {
    check(
        &[(
            "trait A { def f = 1 }\ntrait B { def f = 2 }\nclass C extends A, B\n",
            "class C inherits conflicting members:\n  method f in trait A  and\n  method f in trait B",
        )],
        &[
            "trait TCommon { def f: String }
class C1 extends TCommon { def f = \"in C1\" }
trait TOverrider { this: TCommon =>
  override def f = \"in TOverrider\"
}
class C2 extends C1 with TOverrider\n",
            "abstract class FileOps { def withLock[R](start: Long = 0): Option[R] }
trait DefaultFileOps { self: DefaultPath =>
  override def withLock[R](start: Long = 5): Option[R] = None
}
class DefaultPath extends FileOps with DefaultFileOps\n",
            "import scala.annotation.unchecked.uncheckedOverride
trait Base[T] { def max[U <: T](x: U, y: U): U = x; def mux(x: String = \"ex\") = x }
trait Sub[T] extends Base[T] {
  @uncheckedOverride def max[U <: T](x: U, y: U): U = x
  @uncheckedOverride def min[U <: T](x: U, y: U): U = x
  @uncheckedOverride def mux(x: String = \"nox\") = x
}\n",
            "object a { trait T { println(\"a\") } }
object b { trait T { println(\"b\") } }
trait C extends a.T with b.T\n",
        ],
    );
}

#[test]
fn private_definitions_leaking_through_signatures() {
    check(
        &[
            (
                "class O { private val x: Int = 1\n  class I { def f: x.type = x } }\n",
                "non-private method f in class I refers to private value x",
            ),
            (
                "class O { private class P\n  def f(p: P) = 1 }\n",
                "non-private method f in class O refers to private class P",
            ),
            (
                "trait A { private class P\n  class I[T <: P] }\n",
                "non-private constructor I in class I refers to private class P",
            ),
            (
                "class O { private class P\n  class Q extends P }\n",
                "non-private class Q in class O refers to private class P",
            ),
            (
                "object S { private type T\n  object A { private[S] def b: T = ??? }\n  export A.* }\n",
                "non-private method b in object S refers to private type T",
            ),
        ],
        &[
            "class O { private type T = Int\n  def f: T = 1\n  val g: List[T] = Nil }\n",
            "class O { private class P\n  private def f: P = new P\n  private[this] val g = f }\n",
            "class O { private class P\n  class I { private def f: P = new P } }\n",
            "object O { private class P\n  def f: Int = { val p = new P; 1 } }\n",
            "class O[T] { private val x: T = ???\n  def f: T = x }\n",
            "object O { private object M { class X; val x = 1 }\n  def f: M.X = new M.X\n  def g: M.x.type = M.x }\n",
        ],
    );
}

#[test]
fn members_against_refinements() {
    check(
        &[
            ("def f(x: Any { def m: Int }): Any { val m: Int } = x\n", ""),
            ("class C { def m: Int = 1 }\ndef f(x: C): Any { val m: Int } = x\n", ""),
            ("class C { var m: Int = 1 }\ndef f(x: C): Any { val m: Int } = x\n", ""),
            (
                "import scala.annotation.targetName\nclass C { @targetName(\"n\") def m(): Unit = () }\n\
                 def f(x: C): Any { def m(): Unit } = x\n",
                "",
            ),
            ("class C[X] { def m(x: X): Int = 1 }\nval v: { def m(x: String): Int } = new C[String]\n", ""),
        ],
        &[
            "def f(x: Any { val m: Int }): Any { def m: Int } = x\n",
            "class C { val m: Int = 1 }\ndef f(x: C): Any { val m: Int } = x\n",
            "class C { var m: Int = 1 }\ndef f(x: C): Any { def m: Int } = x\n",
            "class C { def m(x: String): Int = 1 }\nval v: { def m(x: String): Int } = new C\n",
            "val b: { def length: Int } = \"s\"\n",
            "val b: { def length(): Int } = \"s\"\n",
            "val f: Function1[Int, Int] { def apply(x: Int): Int } = x => x\n",
            "val g: (Object & Comparable[String]) { def toString: String } = \"s\"\n",
            "class C { def m(): Int = 1 }\nval a: { def m: Int } = new C\n",
            "class C { override def toString() = \"c\" }\nval a: { def toString: String } = new C\n",
            "class D[X] { def m(x: X): Int = 1 }\nclass A[T <: { def m(x: String): Int }]\n\
             val a = new A[D[String]]\n",
            "class D[X] { def m(x: X): Int = 1 }\ntrait S { self: { def m(x: String): Int } => }\n\
             class E extends D[String] with S\n",
        ],
    );
}

#[test]
fn by_name_function_parameters_are_not_values() {
    check(
        &[("val a: Int => Int = x => x\nval b: (=> Int) => Int = a\n", "")],
        &["val a: (=> Int) => Int = x => x\nval b: (=> Int) => Any = a\nval c: Int => Int = x => x\n"],
    );
}

#[test]
fn by_name_conversions_do_not_capture_wildcards() {
    let program = |conversion: &str| {
        format!(
            "import scala.language.implicitConversions\nclass Inv[T](val v: T)\nclass R\n\
             implicit def {conversion}: R = R()\ndef i: Inv[?] = Inv(1)\nval r: R = i\n"
        )
    };
    check(
        &[(&program("c[T](x: => Inv[T])"), "")],
        &[&program("c[T](x: Inv[T])"), &program("c(x: => Inv[?])")],
    );
}

#[test]
fn type_selections_on_by_name_parameters_and_variables() {
    check(
        &[
            (
                "trait Box { type T; val v: T }\ndef f(z: => Box) =\n  val w: z.T = z.v\n  w\n",
                "(z : => Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\nvar b: Box = new Box { type T = Int; val v = 1 }\nval w: b.T = b.v\n",
                "(b : Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\nclass C(var c: Box) { def g = { val q: c.T = c.v; q } }\n",
                "(C.this.c : Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\ninline def h(inline y: Box) = { val q: y.T = y.v; q }\n",
                "(y : Box) is not a valid type prefix, since it is not an immutable path\nInline parameters",
            ),
        ],
        &[
            "trait Box { type T; val v: T }\ndef f(z: Box) =\n  val w: z.T = z.v\n  w\n",
            "trait Box { type T; val v: T }\nval b: Box = new Box { type T = Int; val v = 1 }\nval w: b.T = b.v\n",
        ],
    );
}

#[test]
fn type_selections_through_unstable_prefixes_and_by_name_fields() {
    check(
        &[
            (
                "trait Box { type T; val v: T }\nclass Outer { val b: Box = new Box { type T = Int; val v = 1 } }\ndef f =\n  var o = new Outer\n  val w: o.b.T = o.b.v\n  w\n",
                "(Outer#b : Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\nclass Outer { val b: Box = new Box { type T = Int; val v = 1 } }\ndef mo: Outer = new Outer\ndef f = { val w: mo.b.T = mo.b.v; w }\n",
                "(Outer#b : Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\nclass K(z: => Box):\n  def g: Any =\n    class Inner:\n      val w: z.T = z.v\n    new Inner().w\n",
                "(K.this.z : => Box) is not a valid type prefix, since it is not an immutable path",
            ),
            (
                "trait Box { type T; val v: T }\ndef f(z: => Box) =\n  import z.T\n  0\n",
                "(z : => Box) is not a valid import prefix, since it is not an immutable path",
            ),
        ],
        &[
            "trait Box { type T; val v: T }\nobject O { val b: Box = new Box { type T = Int; val v = 2 } }\ndef f = { val w: O.b.T = O.b.v; w }\n",
            "trait Box { type T; val v: T }\nclass D(val z: Box):\n  class Inner:\n    val w: z.T = z.v\n",
        ],
    );
}

#[test]
fn assignments_through_wildcard_prefixes() {
    check(
        &[("class B[T](var v: T)\ndef f(s: B[String]) =\n  var b: B[?] = s\n  val x = b.v\n  b.v = x\n", "")],
        &[
            "class B[T](var v: T)\ndef f(b: B[?]) = b.v = b.v\n",
            "class B[T](var v: T)\ndef f(s: B[Any]) =\n  var b: B[? >: String] = s\n  b.v = \"a\"\n",
        ],
    );
}

#[test]
fn conversions_to_object_or_null_are_not_searched() {
    check(
        &[("class W\ngiven Conversion[Any, W] = _ => W()\ndef f[T](x: AnyRef, y: T) = x eq y\n", "")],
        &["def f[T <: AnyRef](x: T, y: T) = x eq y\n"],
    );
}

#[test]
fn sequence_arguments_of_unions_or_intersections_of_arrays_are_refused() {
    let error = "unsupported sequence argument of a union or intersection of arrays";
    check(
        &[
            ("def m(xs: Any*) = xs.length\ndef f(a: Array[Int] | Array[String]) = m(a*)\n", error),
            ("def m(xs: Any*) = xs.length\ndef f(a: Array[Int] & Array[Any]) = m(a*)\n", error),
            (
                "def m(xs: Any*) = xs.length\ndef f(p: Boolean, a: Array[Any], b: Array[Any]) = m((if p then a else b)*)\n",
                error,
            ),
        ],
        &[
            "def m(xs: Any*) = xs.length\ndef f(a: Array[Int] | Null) = m(a*)\n",
            "def m(xs: Any*) = xs.length\ndef f(a: List[Int] | Vector[String]) = m(a*)\n",
        ],
    );
}

#[test]
fn upper_bounds_merging_a_wildcard_application_are_not_below_both() {
    let program = "class P[A, B](val a: A, val b: B)
trait L
trait R
def g[T](f: T => Unit, h: T => Unit): T => Unit = f
def use(x: P[L, Int] & P[R, Int]) = g((y: P[L, Int]) => (), (y: P[? <: R, Int]) => ())(x)\n";
    check(&[(program, "Found:    (x : P[L, Int] & P[R, Int])\nRequired: P[? >: L <: L & R, Int]")], &[]);
}

#[test]
fn f_bounded_wildcard_arguments_type_the_call_without_a_view() {
    let program = "import scala.language.implicitConversions
trait Template[+T <: Template[T]]:
  type Clone <: T { type Clone = Template.this.Clone }
  val self: Clone
class A:
  def eat[F <: Template[F]](food: F): String = \"template\"
class B:
  def eat(food: Any): String = \"any\"
given Conversion[A, B] = _ => B()
val food: Template[?] = null
def test = A().eat(food.self)
";
    check(&[], &[program]);
}

#[test]
fn subtype_checks_over_the_depth_budget_are_refused() {
    let program = "class L[+A]
type A1[X] = L[L[L[L[L[L[L[L[L[L[X]]]]]]]]]]
type A2[X] = A1[A1[A1[A1[A1[A1[A1[A1[A1[A1[X]]]]]]]]]]
type A3[X] = A2[A2[A2[X]]]
type B1[X] = L[L[L[L[L[L[L[L[L[L[X]]]]]]]]]]
type B2[X] = B1[B1[B1[B1[B1[B1[B1[B1[B1[B1[X]]]]]]]]]]
type B3[X] = B2[B2[B2[X]]]
def g(x: A3[Int]): B3[AnyVal] = x
";
    let Some(Err(Fallback::Unsupported { what, .. })) = typed_by(program, Units::default()) else {
        assert!(universe().is_none(), "not refused");
        return;
    };
    assert_eq!(what, tasty::SUBTYPES_TOO_DEEP);
}

/// A method overriding one with a parameter of the recursive match alias `Tuple.Append`, as
/// Kreuzberg's `PathCodec.RecursivePath.PathElement` (#799).
#[test]
fn overrides_with_a_recursive_match_alias_parameter_stay_within_the_depth_budget() {
    let program = "import scala.Tuple.:*
trait Codec[S] { def encode(value: S): String }
class PathElement[T, P <: Tuple] extends Codec[P :* T] {
  def encode(value: P :* T): String = value.toString
}
class Aliased[T, P <: Tuple] extends Codec[P :* T] {
  type U = T
  def encode(value: P :* U): String = value.toString
}
";
    check(&[], &[program]);
}

#[test]
fn alternatives_narrowing_a_method_type_parameter_unrelatedly_keep_no_gadt_bound() {
    let program = "trait A
trait B extends A
enum Expr[T]:
  case IsA() extends Expr[A]
  case IsB() extends Expr[B]
import Expr.*
def f[T](e: Expr[T]): T = e match
  case IsA() | IsB() => new B {}
";
    check(&[(program, PLAIN_MISMATCH)], &[]);
}

/// A type an outer pattern binds is narrowed by a nested case on a case object only inside that
/// case, by a lower bound from a covariant parameter, as an alias from an invariant one (E007 at
/// each use beyond that).
#[test]
fn types_bound_by_an_outer_pattern_are_narrowed_by_nested_cases_only_as_far_as_sound() {
    let defs = "sealed trait As[+T]
case object AsBytes extends As[Array[Byte]]
case class Mapped[T, T2](raw: As[T], g: T => T2, mk: () => T) extends As[T2]
sealed trait Inv[T]
case object IInt extends Inv[Int]
case object IStr extends Inv[String]
case class W[T](inv: Inv[T], v: T)
";
    let leak = format!(
        "{defs}def leak(x: As[Int]): Int = x match
  case m: Mapped[t, Int] =>
    m.raw match
      case AsBytes => 0
      case _       => 0
    m.g(Array[Byte]())
  case _ => 0
"
    );
    let lower_only = format!(
        "{defs}def lowerOnly(x: As[Int]): Array[Byte] = x match
  case m: Mapped[t, Int] =>
    m.raw match
      case AsBytes => m.mk()
      case _       => ???
  case _ => ???
"
    );
    let wrong_type = format!(
        "{defs}def wrongType(x: Any): String = x match
  case w: W[t] =>
    w.inv match
      case IInt => w.v
      case _    => \"\"
  case _ => \"\"
"
    );
    let sibling = format!(
        "{defs}def sibling(x: Any): Int = x match
  case w: W[t] =>
    w.inv match
      case IInt => w.v + 1
      case IStr => w.v + 1
  case _ => 0
"
    );
    check_codes(&[
        (leak.as_str(), &[(7, "Array[Byte]()")]),
        (lower_only.as_str(), &[(7, "()\n")]),
        (wrong_type.as_str(), &[(7, "v\n")]),
        (sibling.as_str(), &[(7, "w.v + 1\n  case _")]),
    ]);
}

/// A pattern-bound type of an abstract type's argument keeps its declared bound only (E007).
#[test]
fn types_bound_in_an_abstract_types_argument_keep_their_bounds() {
    let program = "import scala.compiletime.ops.int.S
def h[N <: Int](n: N): String = n match
  case _: S[m] =>
    val k: m = 0
    \"x\"
  case _ => \"y\"
def g[G[_]](x: Any): G[Int] = x match
  case y: G[t] => y
  case _       => ???
";
    check_codes(&[(program, &[(7, "0\n"), (7, "y\n  case _ ")])]);
}

/// A local class completed while a case is typed leaves the marks of the GADT constraint valid:
/// what an inner case narrows ends with it, and an overload is tried with the constraint kept.
#[test]
fn definitions_completed_in_a_gadt_case_keep_its_constraint() {
    let narrowed = "enum E[T]:
  case I extends E[Int]
trait Box[T]
class IntBox extends Box[Int]
def f[T, U](e: E[T], g: Box[U], y: U): Int =
  def r: Int = e match
    case E.I =>
      g match
        case _: Late => 1
        case _ =>
          val n: Int = y
          n + 1
  class Late extends Mid
  class Mid extends IntBox
  r
";
    let overloaded = "enum E[T]:
  case I extends E[Int]
trait Key
object O:
  def over(k: Key { val v: String }, n: String): String = \"s\"
  def over(k: Key { val v: Int }, n: Int): Int = 2
def f[T](e: E[T], x: T): T =
  lazy val k: K = new K
  def r: T = e match
    case E.I =>
      val m: Int = O.over(k, 1)
      x + m
  class K extends Key { val v = 1 }
  r
";
    check(&[(narrowed, "Required: Int")], &[overloaded]);
}

#[test]
fn comparisons_with_null_of_a_value_type_argument() {
    check(
        &[
            (
                "class R[T <: AnyRef] { val u: R[T] = this; def get: T = ??? }\n\
                 def f[T <: AnyVal](r: R[T @unchecked]) = r.u.get != null\n",
                "",
            ),
            ("def f[T <: AnyVal](w: scala.ref.WeakReference[T]) = w.underlying.get != null\n", ""),
        ],
        &[
            "class R[T <: AnyRef] { def get: T = ??? }\ndef f[T <: AnyRef](r: R[T]) = r.get != null\n",
            "class Q[E <: AnyRef] { def this(c: java.util.Collection[? <: E]) = { this(); \
             val e = c.iterator().next(); if e == null then throw new Exception } }\n",
        ],
    );
}

#[test]
fn inferred_types_selecting_a_missing_member() {
    check(
        &[(
            "trait P { type A }\ntrait Q { type A <: P; def f(a: A): a.A }\n\
             object I extends Q { type A = Nothing; def f(a: A) = a }\n",
            "a.A is not defined in inferred type a.A",
        )],
        &["trait P { type A }\ntrait Q { def f(a: P): a.A }\nobject I extends Q { def f(a: P) = ??? }\n"],
    );
}

#[test]
fn private_members_out_of_reach() {
    check(
        &[
            (
                "import scala.language.implicitConversions\nclass E[L](val l: L)\n\
                 class G { class N private[G](val i: Int) }\n\
                 object S { implicit def c[T](x: T): E[T] = new E(x)\n  object g extends G\n  \
                 import g.N\n  val m = new N(1) }\n",
                "constructor N cannot be accessed as a member of S.g.N from object S.
  private[G] constructor N can only be accessed from class G.",
            ),
            (
                "trait S { private type V = String\n  case class C(v: List[V]) }\n\
                 object O { new S { val c = C(List(\"1\")) } }\n",
                "",
            ),
            (
                "trait S { private type V = String\n  case class C(v: List[V]) }\nclass Sub extends S\n\
                 def f(s: Sub) = s.C(List(\"1\"))\n",
                "",
            ),
        ],
        &[
            "trait S { private type V = String\n  case class C(v: List[V])\n  val c = C(List(\"1\")) }\n",
            "trait S { private type V = String\n  case class C(v: List[V]) }\ndef f(s: S) = s.C(List(\"1\"))\n",
        ],
    );
}

#[test]
fn overrides_with_higher_kinded_or_refined_types() {
    let error = "has incompatible type";
    check(
        &[
            ("class A { type F[X] <: List[X] }\nclass B extends A { type F[X] = Option[X] }\n", error),
            ("class A { type T <: AnyRef { def m: Int } }\nclass B extends A { type T = String }\n", error),
            (
                "class H[F[_]]\nclass A { def f: H[[x] =>> List[x]] = ??? }\n\
                 class B extends A { override def f: H[[x] =>> Option[x]] = ??? }\n",
                error,
            ),
            (
                "class I[T]\nclass A { type F[X <: A] <: I[A] }\nclass B extends A { type F[X <: A] = I[X] }\n",
                error,
            ),
            (
                "trait O { def w: O.F[Int] = ??? }\nobject O { class F[T] }\n\
                 trait S extends O { override def w: S.F[Int] = ??? }\nobject S { class F[T] }\n",
                error,
            ),
        ],
        &[
            "class A { type F[G[X] <: List[X]] <: Seq[Int] }\nclass B extends A { type F[G[X] <: List[X]] = G[Int] }\n",
            "trait O { def w: O.F[Int] = ??? }\nobject O { class F[T] }\n\
             trait S extends O { override def w: S.F[Int] = ??? }\nobject S { class F[T] extends O.F[T] }\n",
            "class A { type F[X] <: Seq[X] }\nclass B extends A { type F[X] = List[X] }\n",
            "class A { type F[X <: A] <: A }\nclass B extends A { type F[X <: A] = X }\n",
            "class A { class N; type T <: N }\nclass B extends A { class M extends super.N; type T = M }\n",
            "class A { type T <: AnyRef { def length(): Int } }\nclass B extends A { type T = String }\n",
            "class H[F[_]]\nclass A { def f: H[[x] =>> List[x]] = ??? }\n\
             class B extends A { override def f: H[[y] =>> List[y]] = ??? }\n",
            "trait L { type S <: L; type M <: L { type M = L.this.S } }\n\
             trait I extends L { type S = I; type M = E }\ntrait E extends L { type S = E; type M = I }\n",
        ],
    );
}

#[test]
fn type_members_inherited_from_two_traits_with_disjoint_bounds() {
    let error = "has incompatible type";
    check(
        &[
            (
                "trait Z { type R; type Env = R }\ntrait L { type R; type Env <: AnyRef }\n\
                 trait Both extends Z with L\n",
                error,
            ),
            (
                "trait Z { type R; type Env = R }\ntrait L { type R; type Env <: AnyRef }\n\
                 trait Both extends L with Z\n",
                error,
            ),
            ("trait A { type T = Int }\ntrait B { type T = String }\ntrait C extends A with B\n", error),
            ("trait A { type F[_] }\ntrait B { type F }\ntrait Z extends A with B\n", error),
            ("trait A { type F[_, _] }\ntrait B { type F[_] }\ntrait Z extends A with B\n", error),
        ],
        &[
            "trait A { type T <: Int }\ntrait B { type T <: String }\ntrait C extends A with B\n",
            "trait A { type E = String }\ntrait B { type E <: AnyRef }\ntrait C extends A with B\n\
             trait D extends B with A\n",
            "trait A { type T >: Int }\ntrait B { type T = Int }\ntrait C extends A with B\n\
             class G extends B with A\n",
            "trait D { type R <: AnyRef; type T = R }\ntrait E { type T <: AnyRef }\ntrait F extends D with E\n",
            "trait A { type F[X] <: Seq[X] }\ntrait B { type F = List }\ntrait Z extends A with B\n",
            "trait A { type G[_]; type F <: G }\ntrait B { type F[X] }\ntrait Z extends A with B\n",
            "trait A { type F[_] }\ntrait B { type F <: AnyKind }\ntrait Z extends A with B\n",
        ],
    );
}

#[test]
fn opaque_aliases_referring_to_each_other() {
    let error = "Cyclic reference involving type A";
    check(
        &[
            ("object O { opaque type A = List[B]; opaque type B = List[A] }\n", error),
            ("object O { opaque type A <: List[B] = List[B]; type B = Seq[A] }\n", error),
        ],
        &[
            "object O { type A = List[B]; opaque type B = List[A] }\n",
            "object O { type B = List[A]; opaque type A = List[B] }\n",
        ],
    );
}

#[test]
fn bounds_through_arguments_referring_to_each_other() {
    let error = "Cyclic reference involving type A";
    check(
        &[
            ("class S[A <: B, B <: List[A]]\n", error),
            ("class S[A <: B, B <: Comparable[A]]\n", error),
            ("object O { def f[A <: B, B <: Option[A]]: Unit = () }\n", error),
            ("class S[A <: B, B <: List[List[A]]]\n", error),
            ("class S[A >: Nothing <: B, B <: List[A]]\n", error),
            ("class S[A <: B, B <: (A, Int) | Null]\n", error),
            ("class S[A <: B, B <: A => Int]\n", error),
            ("trait T { type A <: B; type B <: List[A] }\n", error),
            ("class S[A <: B, B <: A]\n", "upper bound B of type A refers back to the type itself"),
            ("class S[A >: B, B <: A]\n", "lower bound B of type A refers back to the type itself"),
            (
                "trait N { type A = B => Int; type B = A => Int }\n",
                "alias N.this.B => Int of type A refers back to the type itself",
            ),
            (
                "trait N { type K >: (L => Int); type L >: (K => Int) }\n",
                "lower bound N.this.L => Int of type K refers back to the type itself",
            ),
        ],
        &[
            "class S[B <: List[A], A <: B]\n",
            "class S[A <: B, B]\n",
            "class S[A <: B, B <: Comparable[B]]\n",
            "class S[A <: Comparable[B], B <: Comparable[A]]\n",
            "class S[A >: B, B <: List[A]]\n",
            "class S[A <: Map[B, Int], B <: Option[A]]\n",
            "trait T { type B <: List[A]; type A <: B }\n",
            "trait T { type A >: B; type B <: List[A] }\n",
            "trait N { type F }\ntrait X[+M <: N]\nclass S[A <: N { type F <: B }, B <: X[A]]\n",
            "trait F1 { type A <: (B => Int); type B <: (A => Int) }\n",
            "trait T { type A <: List[B]; type B <: List[A] }\n",
            "class C[T]\ntrait T { type A <: C[B]; type B <: C[A] }\n",
            "trait T { type A <: { type U = B }; type B <: { type U = A } }\n",
            "trait T { type A <: Option[B]; type B <: A }\n",
            "trait T { type A <: (B, Int) => B; type B <: A => Int }\n",
            "class S[A <: List[B], B <: List[A]]\n",
        ],
    );
}

#[test]
fn refinement_and_type_lambda_bounds_referring_to_each_other() {
    let i22257 = "trait NodeK { type FBound }
trait Fixed[+N <: NodeK]
type Bound1 <: FP1
type FP1 = Fixed[Node1]
type Node1 = NodeK { type FBound <: Bound1 }
type FP2 = Fixed[Node2]
type Bound2 <: FP2
type Node2 = NodeK { type FBound <: Bound2 }
type Node3 = NodeK { type FBound <: Bound3 }
type FP3 = Fixed[Node3]
type Bound3 <: FP3
type Bound4 <: FP4
type Node4 = NodeK { type FBound <: Bound4 }
type FP4 = Fixed[Node4]
type FP5 = Fixed[Node5]
type Node5 = NodeK { type FBound <: Bound5 }
type Bound5 <: FP5
type Node6 = NodeK { type FBound <: Bound6 }
type Bound6 <: FP6
type FP6 = Fixed[Node6]\n";
    check(
        &[
            (
                "trait N { type F }\ndef g(x: N { type F <: G; type G <: List[F] }) = 1\n",
                "Cyclic reference involving type F",
            ),
            (
                "trait N { type F; type G }\ndef k(x: N { type F <: G; type G <: F }) = 1\n",
                "upper bound <refinement>.this.G of type F refers back to the type itself",
            ),
            ("type L1 = [A <: A] =>> Int\n", "upper bound A of type A refers back to the type itself"),
            ("type L2 = [A <: B, B <: List[A]] =>> Int\n", "Cyclic reference involving type A"),
            (
                "type L3 = [A >: B, B <: A] =>> Int\n",
                "lower bound B of type A refers back to the type itself",
            ),
        ],
        &[
            i22257,
            "trait N { type F; type G }\ndef k(x: N { type F <: G; type G <: List[Int] }) = 1\n",
            "trait N { type F; type G }\ndef k(x: N { type G <: List[F]; type F <: Int }) = 1\n",
            "type L = [A <: B, B] =>> Int\n",
            "type L = [A <: Comparable[A]] =>> Int\n",
            "type L = [B <: List[A], A <: B] =>> Int\n",
        ],
    );
}

#[test]
fn cyclic_errors_are_at_a_point() {
    let cases = [
        ("trait N { type +++ }\ndef k(x: N { type +++ <: +++ }) = 1\n", "+++ <:", 140),
        ("type L = [ +++ <: +++ ] =>> Int\n", "+++ <:", 140),
        ("class S[A <: B, B <: List[A]]\n", "List", 46),
    ];
    for (text, at, code) in cases {
        let Some(Err(Fallback::Errors(d))) = typed(text) else {
            assert!(universe().is_none(), "no errors for {text}");
            return;
        };
        let first = d.unique()[0];
        let point = text.find(at).expect("the point") as u32;
        assert_eq!(first.id.map(|id| id.code.number()), Some(code), "{text}");
        assert_eq!((first.start, first.end, first.offset), (point, point, Some(point)), "{text}");
    }
}

#[test]
fn types_bounded_by_arrays_of_themselves() {
    check(
        &[
            ("class C[F[x] <: Array[F[x]]]\n", "type bounded by an array of itself"),
            ("class C[T <: Array[T]]\n", "type bounded by an array of itself"),
            ("class C[T <: Array[Array[T]] | Null]\n", "type bounded by an array of itself"),
            ("def f[T <: Array[T]](x: T) = x\n", "type bounded by an array of itself"),
        ],
        &[
            "class C[T <: Array[Int]]\n",
            "class C[T <: Comparable[T]]\n",
            "class C[T, U <: Array[T]]\n",
            "trait C { type T <: Array[Array[T]] }\n",
        ],
    );
}

#[test]
fn erasing_a_type_bounded_by_an_array_of_itself_is_refused() {
    let Some(mut u) = universe() else { return };
    let source = SourceFile::new("main.scala", "trait C { type T <: Array[T]; def f(x: T): T }\n");
    let dumped = typer::dump::dump(&mut u, &source, &[], true, false);
    assert!(dumped.contains(tasty::ARRAY_OF_ITSELF), "{dumped}");
}

#[test]
fn conversions_of_a_qualifier_do_not_convert_the_arguments() {
    let conversions = "import scala.language.implicitConversions\nclass Q { def m(x: Boolean) = 0 }\n\
                       class A { def m(x: BigInt) = 1 }\nclass B { def m(x: String) = 2 }\n";
    let both = "implicit def toA(q: Q): A = A()\nimplicit def toB(q: Q): B = B()\n";
    let ambiguous = format!("{conversions}object O {{\n{both}val r = Q().m(1) }}\n");
    let single = format!("{conversions}object O {{\nimplicit def toA(q: Q): A = A()\nval r = Q().m(1) }}\n");
    let no_member = format!(
        "{conversions}class P\nobject O {{\nimplicit def pA(p: P): A = A()\nimplicit def pB(p: P): B = B()\n\
         val r = P().m(1) }}\n"
    );
    let argument_scope = format!(
        "{conversions}class W\nobject W {{ implicit def toA2(q: Q): A2 = A2() }}\n\
         class A2 {{ def m(w: W, y: BigInt) = 1 }}\nval r = Q().m(W(), 1)\n"
    );
    let by_type = format!("{conversions}object O {{\n{both}val r = Q().m(\"s\") }}\n");
    let converted = format!("{conversions}object O {{\n{both}val r = Q().m(BigInt(1)) }}\n");
    check(
        &[(ambiguous.as_str(), ""), (&single, ""), (&no_member, ""), (&argument_scope, "")],
        &[by_type.as_str(), &converted],
    );
}

#[test]
fn conversions_to_protected_jdk_and_public_members_are_ambiguous() {
    let prelude = "import scala.language.implicitConversions\nclass X\n";
    let to_p = "implicit def toP(x: X): P = P()\n";
    let range = format!(
        "{prelude}class P:\n  def removeRange(from: Int, to: Int): String = \"P\"\n{to_p}\
         implicit def toList(x: X): java.util.ArrayList[String] = java.util.ArrayList[String]()\n\
         val r = X().removeRange(0, 0)\n"
    );
    let clone = format!(
        "{prelude}class P:\n  override def clone(): String = \"P\"\n{to_p}\
         implicit def toThread(x: X): Thread = Thread()\nval r = X().clone()\n"
    );
    let ambiguous = "ambiguous implicit conversions";
    check(&[(clone.as_str(), ambiguous), (&range, ambiguous)], &[]);
}

#[test]
fn a_conversion_to_nothing_is_a_candidate_for_any_member() {
    let prelude = "import scala.language.implicitConversions\nclass Box\nclass HasOp { def op: String = \"op\" }\n\
                   implicit def toHasOp(b: Box)(implicit ev: DummyImplicit): HasOp = new HasOp\n";
    let both = format!(
        "{prelude}implicit def toNothing(b: Box)(implicit ev: DummyImplicit): Nothing = ???\nval r = Box().op\n"
    );
    let single = format!("{prelude}val r = Box().op\n");
    check(&[(both.as_str(), "ambiguous implicit conversions")], &[&single]);
}

/// An argument that mismatches the failed member inside it, as `Some("x")` for an
/// `Option[Int]`, gets the view, unlike in dotty (docs/upstream-bugs.md, 37); one
/// erroneous by itself fails again with the view's member.
#[test]
fn arguments_erroneous_against_the_member_try_a_view_on_the_qualifier() {
    let classes = "import scala.language.implicitConversions\n\
                   class A { def q(x: Option[Int], y: Int) = 0; def m(x: A, y: Int) = 0 }\n\
                   class B { def q(x: Option[String], y: String) = 1; def m(x: B, y: String) = 1 }\n\
                   object A { implicit def toB(a: A): B = B() }\n";
    let inner = format!("{classes}val r = A().q(Some(\"x\"), \"s\")\n");
    let in_block = format!("{classes}def side() = 1\nval r = A().q({{ side(); Some(\"x\") }}, \"s\")\n");
    let branch = format!("{classes}val b = B()\nval r = A().m(if b.m(b, \"\") > 0 then b else b, \"s\")\n");
    let outside = format!("{classes}def side() = 1\nval r = A().q({{ side(); None }}, \"s\")\n");
    let by_itself = format!("{classes}val r = A().q(Some(nope), \"s\")\n");
    check(&[(by_itself.as_str(), "nope")], &[inner.as_str(), &in_block, &branch, &outside]);
}

#[test]
fn a_view_on_the_qualifier_takes_arguments_with_their_using_clauses_applied() {
    let text = "class Name(val s: String)\nclass Ctx\n\
                object Decorators { extension (s: String) def concat(name: Name)(using Ctx): String = s + name.s }\n\
                import Decorators.*\n\
                class Sym(n: Name) { def name(using Ctx): Name = n }\n\
                def conv(sym: Sym)(using Ctx): String = \"to\".concat(sym.name)\n";
    check(&[], &[text]);
}

/// `{ val v = 5; v }` typed against `Long` is a `Long`, which dotty keeps for the view's `Any`,
/// also after the expected type `?T` of `id` got a bound; `List.empty` typed against `List[?T]`
/// is kept with the instance of its own variable, as dotty does.
#[test]
fn a_view_on_the_qualifier_keeps_arguments_typed_after_constraints_changed() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.language.implicitConversions\n\
                class A { def f(x: Long, y: Int): Long = 0L; def q[T](x: List[T], y: Int) = 0 }\n\
                class B { def f(x: Any, y: String): Any = x; def q(x: Any, y: String) = 1 }\n\
                object A { implicit def toB(a: A): B = B() }\ndef id[T](t: T): T = t\n\
                val direct = A().f({ val v = 5; v }, \"s\")\n\
                val nested = id(A().f({ val v = 5; v }, \"s\"))\n\
                val fresh = A().q({ val v = 5; List.empty }, \"s\")\n\
                val inner = id(A().q({ val v = List.empty; v }, \"s\"))\n";
    assert_eq!(outcome(text), Ok(()), "{text}");
}

#[test]
fn checks_of_single_constructs() {
    check(
        &[
            ("class A[T]\nclass B extends A[?]\n", "Type argument must be fully defined"),
            ("class C[?]\n", "`?` is not a valid type name"),
            ("class C[M[?]]\n", "`?` is not a valid type name, use `_`"),
            ("def f[?] = 1\n", "`?` is not a valid type name"),
            ("class L[T] { class P }\nobject O { def f(x: L#P) = 1 }\n", "Required: ?{ P: ? }"),
            (
                "trait T { def m = 1 }\nobject O extends T { inline def i = super[T].m }\n",
                "Super call not allowed in inlineable method i",
            ),
            (
                "trait T { type X = Int }\nclass O extends T { inline def i: super.X = 1 }\n",
                "Super call not allowed in inlineable method i",
            ),
            (
                "import language.experimental.saferExceptions\nclass E extends Exception\n\
                 def f(): Int = try 1 catch { case _: E if false => 2 }\n",
                "if no pattern guard is given",
            ),
            (
                "import language.experimental.saferExceptions\ncase class E(i: Int) extends Exception\n\
                 def f(): Int = try 1 catch { case E(_) => 2 }\n",
                "for cases of the form `ex: T`",
            ),
            (
                "import language.experimental.saferExceptions\nclass E extends Exception\n\
                 object X { def unapply(e: E): Option[Int] = Some(1) }\n\
                 def f(): Int = try 1 catch { case X(_) => 2 }\n",
                "for cases of the form `ex: T`",
            ),
            (
                "import language.experimental.saferExceptions\nclass E extends Exception\nclass F extends Exception\n\
                 def f(): Int = try 1 catch { case _: E | _: F => 2 }\n",
                "for cases of the form `ex: T`",
            ),
        ],
        &[
            "class A[T]\nclass B extends A[Int]\ndef f = new A[String]\n",
            "class C[F[_], `x`]\n",
            "class L[T] { class P }\nobject O { def f(x: L[Int]#P) = 1 }\n",
            "trait T { def m = 1 }\nobject O extends T { def i = super[T].m }\n",
            "trait T { def m = 1 }\nobject O { inline def i = { class C extends T { def n = super.m }; 1 } }\n",
            "import language.experimental.saferExceptions\nclass E extends Exception\n\
             def f(): Int = try 1 catch { case _: E => 2 }\n",
            "import language.experimental.saferExceptions\nclass E extends Exception\nclass F extends Exception\n\
             def f(): Int = try { if true then throw E() else throw F() } catch { case _: (E | F) => 2 }\n",
            "import language.experimental.saferExceptions\nclass E extends Exception\n\
             def f(): Int = try 1 catch { case a @ (b: E) => 2 }\n",
        ],
    );
}

#[test]
fn exports_of_a_java_class_skip_its_statics() {
    check(
        &[("export java.util.UUID\ndef foo = println(UUID.randomUUID())\n", "")],
        &["export java.util.UUID\ndef bar = println(new UUID(1, 2))\n"],
    );
}

/// A value selected through an inline proxy of a skolem's type is selected on the skolem: the
/// invariant `Set[c.v.type]` is `Set[?1.v.type]`, as in dotty (`tests/inlined/skolem_select`).
#[test]
fn values_selected_through_proxies_of_skolems() {
    let cell = "class Cell(val v: Int)\n";
    check(
        &[],
        &[&format!(
            "{cell}transparent inline def wrap(c: Cell) =
  val r: Option[c.v.type] = Some(c.v)
  r
def g: Option[Int] = wrap(new Cell(3))\n"
        )],
    );
}

/// A skolem in a refinement of an inferred type, the argument of a lambda's variant parameter, is
/// approximated by the lambda applied to its bounds: dotty infers `Box{type R >: F[Nothing] <:
/// F[Cell]}`, which `Box{type R <: Cell}` stands for.
#[test]
fn skolems_in_refined_aliases_distribute_over_variant_parameters() {
    check(
        &[],
        &["class Cell(val v: Int)
type F[X] = X
trait Box { type R }
def mk(c: Cell): Box { type R = F[c.type] } = new Box { type R = F[c.type] }
def g = mk(new Cell(1))
def use(b: Box { type R <: Cell }) = 1
def u = use(g)\n"],
    );
}

#[test]
fn outer_type_parameters_of_a_method_with_an_inferred_result_stay_outer_in_compared_binders() {
    check(
        &[(
            "class L[T](t: T) { def app[E](x: E): T = t }
def m1[E](e: E) =
  val f: L[E] { def app[E](x: E): E } = new L[E](e)
  f\n",
            "",
        )],
        &[],
    );
}

#[test]
fn exports_of_a_package_skip_its_packages() {
    check(&[("package A { package inner { class D } }\npackage B { export A.inner }\n", "")], &[]);
}

#[test]
fn java_class_constructor_arguments_are_refused_without_the_jdk() {
    let java = "trait Bind[Z[_]]\nobject J { val b = new Bind[java.util.ArrayList] {} }\n";
    check(&[(java, "unsupported Java class type constructor argument")], &[]);
}

#[test]
fn recursive_match_type_aliases_used_from_outside_their_object() {
    let merge = "object Ops:
  opaque type NT[N <: Tuple, +X <: Tuple] >: X <: Any = X
  type Merge[N <: Tuple, X <: Tuple, Y <: Tuple] = Y match
    case y *: ys => Merge[N, y *: X, ys]
    case EmptyTuple => NT[N, X]
object Test:
  import Ops.*
  def x: Merge[Tuple1[\"a\"], EmptyTuple, Tuple1[1]] = ???
  def y: NT[Tuple1[\"a\"], Tuple1[1]] = x
";
    check(&[], &[merge]);
}

#[test]
fn match_type_patterns_of_aliases_of_refinements_reduce() {
    let aux = "abstract class Key { type Protocol }
final class Ref[-T](val name: String)
object Platform {
  type Aux[P] = Key { type Protocol = P }
  type Service[K <: Aux[_]] = K match {
    case Aux[t] => Ref[t]
  }
}
object M {
  def ref[K0 <: Key](key: K0)(r: Ref[key.Protocol]): Platform.Service[key.type] = r
}
";
    let later = "object S {
  type Service[K <: Key] = Platform.Service[K]
  def rm(m: MultiMap[Key, Service], key: Key, r: Ref[?]): MultiMap[Key, Service] =
    m.removed(key.asKey)(r.asInstanceOf[Ref[key.Protocol]])
}
class MultiMap[T <: AnyRef, K[_ <: T]](val size: Int) {
  def removed(key: T)(value: K[key.type]): MultiMap[T, K] = new MultiMap[T, K](size - 1)
}
object Platform {
  type Aux[P] = Key { type Protocol = P }
  type Service[K <: Aux[_]] = K match {
    case Aux[t] => Ref[t]
  }
}
abstract class Key { type Protocol; def asKey: SKey[Protocol] }
final class Ref[-T](val name: String)
abstract class SKey[T] extends Key { type Protocol = T; def asKey: SKey[T] = this }
";
    check(&[], &[aux, later]);
}

#[test]
fn match_type_patterns_bind_only_lower_case_type_arguments() {
    let refinement = "abstract class Key { type Protocol }
final class Ref[-T](val name: String)
object Platform {
  type Service[K <: Key] = K match {
    case Key { type Protocol = t } => Ref[t]
  }
}
";
    let bare = "final class Ref[-T](val name: String)
type F[X] = X match {
  case t => Ref[t]
}
";
    check(
        &[(refinement, "Not found: type t"), (bare, "Not found: type t")],
        &[
            "type H[X] = X match { case t *: ts => ts }\n",
            "type J[X] = X match { case (t => u) => u }\n",
            "type L[X] = X match { case (t, u) => u }\n",
            "class Box[A]
type t = Int
type M[X] = X match { case Box[`t`] => \"int\"; case _ => \"other\" }
val other: M[Box[String]] = \"other\"
val int: M[Box[Int]] = \"int\"
",
        ],
    );
}

#[test]
fn extension_methods_of_imports_side_by_side_that_both_fit_are_ambiguous() {
    let objects = "object Two:
  extension (i: Int) def wow: Int = 2
object Three:
  extension (i: Int) def wow: Int = 3
object One:
  extension (s: String) def wow: Int = 1
";
    let ambiguous =
        format!("{objects}object T:\n  import One.*\n  import Two.*\n  import Three.*\n  def t = 5.wow\n");
    let outer = format!("{objects}object T:\n  import Two.*\n  def t =\n    import Three.*\n    5.wow\n");
    let fits = format!(
        "{objects}object T:\n  import One.*\n  import Two.*\n  import Three.*\n  def t = \"five\".wow\n"
    );
    check(&[(&ambiguous, "Ambiguous extension methods")], &[&fits, &outer]);
}

#[test]
fn extension_methods_beside_an_import_of_an_erroneous_path_are_ambiguous() {
    let erroneous = "object M:
  object A:
    extension (x: Int) def twice: Int = x * 2
  object B
  def m(): Int =
    import B.missing.*
    import this.A.*
    1.twice
";
    check(&[(erroneous, "value missing is not a member of object M.B\nAmbiguous extension methods")], &[]);
}

#[test]
fn parent_aliases_of_types_a_subclass_overrides_with_a_class_are_typed() {
    let alias = "trait One:
  type Op[A]
  type Alias = Op[Int]
trait M[A]:
  def value: A = ???
trait Two extends One:
  trait Op[A] extends M[A]
  class View2 extends Alias { value.toChar }
";
    let applied = "trait One:
  type Op[A]
  type Alias[A] = Op[A]
trait Two extends One:
  trait Op[A] extends (A => A)
  class View2 extends Alias[Int] { def apply(xs: Int) = xs }
";
    check(&[], &[alias, applied]);
}

#[test]
fn parents_that_are_abstract_types_are_not_class_types() {
    check(
        &[
            (
                "trait B[A] { def v: A }\ntrait One:\n  type Op[A] <: B[A]\n  class C extends Op[Int] { def v = 1 }\n",
                "One.this.Op[Int] is not a class type",
            ),
            (
                "trait B[A] { def v: A }\ntrait One:\n  type Op[A] <: B[A]\n  type Alias = Op[Int]\n  class C extends Alias { def v = 1 }\n",
                "One.this.Op[Int] is not a class type",
            ),
            (
                "trait B\ntrait One:\n  type Op <: B\n  class C extends Op\n",
                "One.this.Op is not a class type",
            ),
            ("trait B\nclass C[T <: B] extends T\n", "T is not a class type"),
        ],
        &[],
    );
}

#[test]
fn ambiguous_givens_of_an_unconstrained_type_variable() {
    let max = "object B:\n  val x = Nil.max\n";
    let both = "class C\nobject O:\n  given a: C = C()\n  given b: C = C()\n  val c = summon[C]\n";
    check(
        &[
            (max, "Ambiguous given instances: both object "),
            (
                max,
                " in object Ordering match type Ordering[B] of parameter ord of method max in trait IterableOnceOps",
            ),
            (
                both,
                "Ambiguous given instances: both given instance a in object O and given instance b in object O \
                 match type C of parameter x of method summon in object Predef",
            ),
        ],
        &["object B:\n  val x = List(1).max\n"],
    );
}

#[test]
fn givens_of_a_stuck_match_alias_and_of_its_argument_bound_are_ambiguous() {
    let program = |a_given: &str| {
        format!(
            "trait TC[A]\ntrait A\ntrait B\nobject A:\n{a_given}\
             type M[X] = X match\n  case B => String\n\
             object M:\n  given [X]: TC[M[X]] with {{}}\n\
             def both[X <: A] = summon[TC[M[X]]]\n"
        )
    };
    let both = program("  given [X]: TC[M[X]] with {}\n");
    check(&[(&both, "ambiguous")], &[&program("  val unused = 0\n")]);
}

#[test]
fn givens_of_one_singleton_type_are_not_ambiguous() {
    let same = "class C\nobject O:\n  val x = C()\n  given a: x.type = x\n  given b: x.type = x\n  val c = summon[C]\n";
    check(&[], &[same]);
}

#[test]
fn tuple_selectors_do_not_name_tuple_elements() {
    let value = "object O { val t = (_1 = 1, _2 = \"s\") }\n";
    let tpe = "object O { val t: (_1: Int, b: String) = null }\n";
    let reported = "_1 cannot be used as the name of a tuple element because it is a regular tuple selector";
    let refused = "tuple selector `_N` as the name of a tuple element";
    let named = "object O { val t: (_a: Int, _1x: String) = (_a = 1, _1x = \"s\") }\n";
    check(&[(value, reported), (tpe, refused)], &[named]);
}

#[test]
fn applied_members_of_one_name_through_related_classes_differ() {
    let base = "trait A:\n  type T[X] <: AnyRef\nclass B extends A:\n";
    let alias = format!("{base}  type T[X] = String\nobject O:\n  def f(x: B#T[Int]): A#T[Int] = x\n");
    let bounded = format!("{base}  type T[X] <: String\nobject O:\n  def f(x: B#T[Int]): A#T[Int] = x\n");
    let path = format!("{base}  type T[X] <: String\nobject O:\n  def f(b: B)(x: b.T[Int]): String = x\n");
    check(&[(&alias, "Found:    (x : String)"), (&bounded, PLAIN_MISMATCH)], &[&path]);
}

#[test]
fn projections_of_parameterized_aliases_referring_to_abstract_members_are_typed() {
    let text = "class C:\n  type E\n  type P[X] = Map[X, E]\nobject O:\n  def k(c: C#P[Int]): Int = c.size\n";
    check(&[], &[text]);
}

#[test]
fn applied_aliases_of_nothing_are_arguments_of_any_kind() {
    let bind = "trait Bind[Z[_]]\ntype F[X] = Nothing\nobject O { val b: Bind[F[Int]] = null }\n";
    check(&[], &[bind]);
}

#[test]
fn members_of_annotated_type_constructors_of_later_classes_are_typed() {
    let flow = "import scala.annotation.unchecked.uncheckedVariance as uV
trait Test:
  def split[I, M](in: Flow[I, Byte, M]): SubFlow[Byte, M, in.Repr]
  def test = split(new Flow[Int, Byte, Unit]).via[Char].merge.filter()
trait FlowOps[+Out, +Mat]:
  type Repr[+O] <: FlowOps[O, Mat] { type Repr[+O] = FlowOps.this.Repr[O] }
  def via[O]: Repr[O] = ???
  def filter(): Repr[Out] = ???
class Flow[-In, +Out, +Mat] extends FlowOps[Out, Mat]:
  type Repr[+O] = Flow[In @uV, O, Mat @uV]
class SubFlow[+Out, +Mat, +F[+_]] extends FlowOps[Out, Mat]:
  type Repr[+O] = SubFlow[O, Mat @uV, F @uV]
  def merge: F[Out] = ???
";
    check(&[], &[flow]);
}

/// A projection `Single[Long]#Append` of an alias whose right-hand side selects a term of `this`
/// (`tail.Append`) is refused: dotty expands it to the alias seen from the class type, through
/// ranges for that term (pos/i12373).
#[test]
fn projections_of_aliases_selecting_a_term_of_this_are_refused() {
    let columns = "sealed trait ColumnSet:
  type Append[That <: ColumnSet] <: ColumnSet
case object Empty extends ColumnSet:
  type Append[That <: ColumnSet] = That
case class Cons[A, B <: ColumnSet](head: A, tail: B) extends ColumnSet:
  type Append[That <: ColumnSet] = Cons[A, tail.Append[That]]
type Single[A] = Cons[A, Empty.type]
object Test:
  def f(x: Single[Long]#Append[Single[String]]) = x
";
    let refusal = "unsupported projection of an alias selecting a term of this on a type";
    check(&[(columns, refusal)], &[]);
}

/// The constructor proxy of a class imported by name or by a wildcard, here without a JDK: an
/// outer definition of its name, or an outer import of it by name beside a wildcard import,
/// makes it ambiguous (E049), a term with an `apply` an outer
/// import supplies is shadowed by it (E177); otherwise it is the class's constructor.
#[test]
fn imported_constructor_proxies_beside_outer_terms_of_their_names() {
    let class = "package p:\n  class K(s: String)\n";
    let outer = "object Outer:\n  object StringBuilder:\n    def apply(s: String): String = \"outer\"\n";
    let jdk = format!(
        "{outer}  object Inner:\n    import java.lang.StringBuilder\n    def run = StringBuilder(\"a\")\n"
    );
    let defined = "object Outer:\n  object K:\n    def apply(s: String): String = \"outer\"\n";
    let named = format!("{class}{defined}  object Inner:\n    import p.K\n    def run = K(\"a\")\n");
    let wild = format!("{class}{defined}  object Inner:\n    import p.*\n    def run = K(\"a\")\n");
    let other = "package r:\n  object K:\n    def apply(s: String): String = \"outer\"\n";
    let inner = "object Outer:\n  object Inner:\n    import p.K\n    def run = K(\"a\")\n";
    let shadowed = format!("{class}{other}import r.K\n{inner}");
    let plain = "package r:\n  object K:\n    val x = 1\n";
    let unshadowed = format!("{class}{plain}import r.K\n{inner}");
    let wild_inner = "object Outer:\n  object Inner:\n    import p.*\n    def run = K(\"a\")\n";
    let named_outside = format!("{class}{other}import r.K\n{wild_inner}");
    let ambiguous = "unsupported ambiguous reference";
    check(
        &[
            (&jdk, ambiguous),
            (&named, ambiguous),
            (&wild, ambiguous),
            (&named_outside, ambiguous),
            (&shadowed, "unsupported constructor proxy shadowing a term"),
        ],
        &[&unshadowed],
    );
}

#[test]
fn package_constructor_proxies_applied_beside_imported_terms_with_apply() {
    let holder =
        "package pb\nobject Holder { object K { def apply(s: String): String = s } }\nimport Holder.*\n";
    let class = "class K(val reason: String)\n";
    let applied = format!("{holder}{class}object Test:\n  def run = K(\"y\")\n");
    let selected = format!("{holder}{class}object Test:\n  def run = K.apply(\"y\")\n");
    check(&[(&applied, "unsupported constructor proxy shadowing a term")], &[&selected]);
}

#[test]
fn object_private_constructors_called_from_the_companion() {
    check(
        &[
            (
                "final class L private[this] (val x: Long) extends AnyVal
object L:
  def make(x: Long): L = new L(x)\n",
                "constructor L cannot be accessed as a member of L from object L.
  private constructor L can only be accessed from class L.",
            ),
            (
                "class P private (val x: Int)\nobject Q:\n  def make: P = new P(1)\n",
                "constructor P cannot be accessed as a member of P from object Q.
  private constructor P can only be accessed from class P.",
            ),
            (
                "class P private (val x: Int)\ndef bad: P = new P(1)\n",
                "constructor P cannot be accessed as a member of P from the top-level definitions in package <empty>.",
            ),
            (
                "class P private (val x: Int)\nobject Q:\n  val f = new Object:\n    def g: P = new P(1)\n",
                "constructor P cannot be accessed as a member of P from anonymous class Object {...}.
  private constructor P can only be accessed from class P.",
            ),
        ],
        &["final class L private (val x: Long) extends AnyVal
object L:
  def make(x: Long): L = new L(x)\n"],
    );
}

#[test]
fn opaque_types_named_by_paths_are_their_aliases_only_in_their_scope() {
    let applied = "class Inv[A]
object Ids:
  opaque type Id = Int
  opaque type L[A] = List[A]
  val a: Ids.L[Int] = List(1)
  val b: List[Int] = a
  val c: Inv[Ids.L[Ids.Id]] = new Inv[List[Int]]
  object N:
    val d: Ids.L[Ids.Id] = Nil
";
    let of_class = "class K:
  opaque type T = Int
  val self: this.type = this
  val v: self.T = 1
";
    let given = "class TC[A]
object TC:
  given TC[String] = new TC[String]
given TC[Int] = new TC[Int]
object Ids:
  opaque type Id = Int
  opaque type S = String
";
    let extending = "trait Mon[A] { extension (a: A) def add(b: A): A }
given Mon[Int] { extension (a: Int) def add(b: Int) = a + b }
object Ids:
  opaque type Id = Int
";
    let both_scopes = "class TC[A]
object O:
  given TC[(Int, String)] = new TC[(Int, String)]
  opaque type A = Int
  object I:
    opaque type B = String
    val a = summon[TC[(O.A, B)]]
";
    check(
        &[
            (&format!("{applied}val e: Ids.L[Int] = List(1)\n"), "Found:    List[Int]\nRequired: Ids.L[Int]"),
            (&format!("{applied}val e: List[Int] = Ids.a\n"), "Required: List[Int]"),
            (&format!("{of_class}class Q(val k: K):\n  val x: k.self.T = 1\n"), "Required: Q.this.k.self.T"),
            (&format!("{of_class}class Q(val k: K):\n  val x: Int = k.v\n"), "Required: Int"),
            (&format!("{given}  val a = summon[TC[Ids.Id]]\n"), "No given instance of type TC[Ids.Id]"),
            (&format!("{given}  val a = summon[TC[Ids.S]]\n"), "No given instance of type TC[Ids.S]"),
            (&format!("{extending}  def a(i: Ids.Id) = i.add(2)\n"), "value add is not a member of Ids.Id"),
            (&format!("{extending}  def a(i: Ids.Id) = i.max(3)\n"), "value max is not a member of Ids.Id"),
            (&format!("{extending}  def a(i: Ids.Id): Integer = i\n"), "Required: Integer"),
        ],
        &[
            applied,
            of_class,
            &format!("{given}  val a = summon[TC[Id]]\n  val b = summon[Ids.Id =:= Int]\n"),
            &format!("{given}  given TC[Int] = new TC[Int]\n  val a = summon[TC[Ids.Id]]\n"),
            both_scopes,
            &format!("{extending}  def a(i: Id) = i.add(2)\n  def b(i: Id): Integer = i.max(3)\n"),
        ],
    );
}

#[test]
fn a_given_shadows_outer_ones_of_its_name_if_its_type_fits_whatever_its_parameters_are() {
    let outer = "trait Pair[A, B]
given x: [A, B] => Pair[A, B] = new Pair[A, B] {}
def pair[A, B](a: A, b: B)(using Pair[A, B]) = ()
object K:
";
    let bounded = format!("{outer}  given x: [A <: AnyVal, B] => Pair[A, B] = new Pair[A, B] {{}}\n");
    let same = format!("{outer}  given x: [A] => Pair[A, A] = new Pair[A, A] {{}}\n");
    let applied = format!("{outer}  given x: [F[_], A, B] => Pair[F[A], B] = new Pair[F[A], B] {{}}\n");
    check(
        &[
            (&format!("{bounded}  val r = pair(\"a\", 1)\n"), "No given instance of type Pair[String, Int]"),
            (&format!("{same}  val r = pair(1, \"a\")\n"), "No given instance of type Pair[Int, String]"),
        ],
        &[
            &format!("{bounded}  val r = pair(1, \"a\")\n"),
            &format!("{same}  val r = pair(1, 2)\n"),
            &format!("{applied}  val r = pair(1, 2)\n  val s = pair(List(1), 2)\n"),
        ],
    );
}

#[test]
fn opaque_aliases_and_type_members_after_the_same_reference_was_compared() {
    let opaque = "object M:
  opaque type T = Int
  val t: T = 1
  def inside(x: T): Int = x
  def same(x: T): T = x
";
    let members = "trait A:
  type T
  def get: T
class B extends A:
  type T = Int
  def get: T = 1
class C extends A:
  type T = String
  def get: T = \"c\"
object Main:
  def b(x: B): Int = x.get
";
    let gadt = "enum Expr[A]:
  case IntE(i: Int) extends Expr[Int]
trait Box { type T; def t: T }
object Main:
  def boxed[A](e: Expr[A], b: Box { type T = A }): A = e match
    case Expr.IntE(_) => val x: Int = b.t; x
";
    check(
        &[
            (&format!("{opaque}def outside: Int = M.same(M.t)\n"), "Found:    M.T\nRequired: Int"),
            (&format!("{members}  def c(x: C): Int = x.get\n"), "Found:    x.T\nRequired: Int"),
            (
                &format!("{gadt}  def after[A](b: Box {{ type T = A }}): Int = b.t\n"),
                "Found:    b.T\nRequired: Int",
            ),
        ],
        &[
            &format!("{opaque}def outside: M.T = M.same(M.t)\n"),
            &format!("{members}  def c(x: C): String = x.get\n"),
            &format!("{gadt}  def after[A](b: Box {{ type T = A }}): A = b.t\n"),
            "def outside(t: M.T): Int = M.toInt(t)
object M:
  opaque type T = Int
  inline def toInt(x: T): Int = x
  def inside(x: T): Int = x
",
            "def outside(t: M.T): Int = M.toInt(t) + M.inside(t)
object M:
  opaque type T = Int
  inline def toInt(x: T): Int = x + 1
  def inside(x: T): Int = x
  def lub(b: Boolean, x: T): Int = if b then x else 1
",
        ],
    );
}

#[test]
fn overrides_of_final_members_are_e164_errors_at_the_member() {
    let wait = "class A:\n  override def wait(): Unit = ()\n";
    let Some(Err(Fallback::Errors(d))) = typed(wait) else {
        assert!(universe().is_none(), "no errors for {wait}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(164));
    assert_eq!(first.offset, Some(wait.find("wait").expect("the name") as u32));
    let base = "class B:\n  final def f: Int = 1\n  def g: Int = 2\n";
    check(
        &[
            (
                wait,
                "error overriding method wait in class Object of type (): Unit;\n  method wait of type (): Unit cannot override final member method wait in class Object",
            ),
            (
                &format!("{base}class C extends B:\n  override def f: Int = 3\n"),
                "error overriding method f in class B of type => Int;\n  method f of type => Int cannot override final member method f in class B",
            ),
        ],
        &[&format!("{base}class C extends B:\n  override def g: Int = 3\n")],
    );
}

#[test]
fn inherited_pairs_a_parent_does_not_check_are_e164_errors() {
    let conflicting = "trait A[X]:\n  def foo(x: X): Unit = ()\ntrait B[X] extends A[X]:\n  def foo(x: Int): Unit = ()\nobject C extends B[Int]\n";
    let Some(Err(Fallback::Errors(d))) = typed(conflicting) else {
        assert!(universe().is_none(), "no errors for {conflicting}");
        return;
    };
    assert_eq!(d.unique()[0].id.map(|id| id.code.number()), Some(164));
    let incompatible = "import java.util.Comparator\ntrait T1[T] { def foo(arg: Comparator[T]): String }\n\
        trait T2[T] extends T1[T] { def foo(arg: Comparator[String]): Int = 0 }\nclass C extends T2[String]\n";
    let accidental = "trait T[X]:\n  def foo(x: X): X\nabstract class A[X] extends T[X]:\n  def foo(x: X): X = x\n  \
        def foo(x: String): String = x\ntrait U[X] extends T[X]:\n  abstract override def foo(x: X): X = super.foo(x)\n\
        object Test extends A[String] with U[String]\n";
    let finals = "trait IO:\n  def c(x: Int): Int = x\ntrait SO extends IO:\n  override final def c(x: Int): Int = x\n\
        trait SOIO extends IO:\n  override def c(x: Int): Int = x\ntrait SOSO extends SOIO with SO\n\
        abstract class AS extends SO\nclass L extends AS with SOSO\n";
    check(
        &[
            (conflicting, "inherits conflicting members"),
            (
                incompatible,
                "method foo in trait T2 of type (arg: java.util.Comparator[String]): Int has incompatible type",
            ),
            (
                accidental,
                "method foo in trait U of type (x: String): String cannot override a concrete member without a third member",
            ),
            (
                finals,
                "method c in trait SOIO of type (x: Int): Int cannot override final member method c in trait SO",
            ),
        ],
        &[
            "trait A:\n  def f: Int = 1\ntrait B extends A:\n  override def f: Int = 2\nclass C extends A with B\n",
            "trait A[X]:\n  def f(x: X): Int = 1\ntrait B extends A[Int]:\n  override def f(x: Int): Int = 2\nclass C extends B with A[Int]\n",
            "trait IO[+A, +CC[_]] { final def ++[B >: A](s: IterableOnce[B]): CC[B] = ??? }
trait MO[K, +V, +CC[_, _] <: IO[?, ?]] extends IO[(K, V), Iterable] {
  def ++[V2 >: V](xs: IterableOnce[(K, V2)]): CC[K, V2] = ???
}
trait Vw[+A] extends IO[A, Vw]
trait MV[K, +V] extends MO[K, V, [X, Y] =>> Vw[(X, Y)]] with Vw[(K, V)]\n",
        ],
    );
}

#[test]
fn classes_and_opaque_types_overridden_are_e164_errors() {
    check(
        &[
            (
                "trait Foo:\n  opaque type Out = Int\nobject Bar extends Foo:\n  override opaque type Out = String\n",
                "type Out cannot be used here - opaque type aliases cannot be overridden",
            ),
            (
                "class C:\n  type T >: String <: Any\nclass D extends C:\n  class T\n",
                "class T has incompatible type",
            ),
            (
                "trait T:\n  class C\ntrait U:\n  class C\nclass C extends T, U\n",
                "error overriding class C in trait T;\n  class C in trait U cannot be used here - class definitions cannot be overridden",
            ),
        ],
        &[
            "class C:\n  type T <: AnyRef\nclass D extends C:\n  class T\n",
            "trait P:\n  val a: P\n  type A <: a.AObject\n  trait AObject\ntrait Q extends P:\n  val a: this.type = this\n  class A() extends AObject\n",
            "trait T:\n  class C\ntrait U extends T\nclass D extends T, U\n",
        ],
    );
}

#[test]
fn private_members_matching_inherited_ones_are_errors() {
    let base = "trait A:\n  def p: Int\n  def getP = p\nclass B extends A:\n  def p: Int = 22\n";
    let named = "import scala.annotation.targetName\nclass A:\n  def foo: Int = 1\nclass C extends A:\n  @targetName(\"foo\") private def bla: Int = 2\n";
    check(
        &[
            (
                &format!("{base}class C extends B:\n  private def p: Int = super.p\n"),
                "private method p cannot override method p in class B",
            ),
            (
                &format!("{base}class E extends B:\n  private var p: Int = 0\n"),
                "cannot override method p in class B",
            ),
            (named, "private method bla cannot override method foo in class A"),
            (
                "class B(val c: Int)\nclass P(private val c: Int) extends B(1):\n  def m = c\n",
                "private value c cannot override value c in class B",
            ),
            (
                "class B:\n  val e = 1\nclass P extends B:\n  private val e = 2\n  def m(o: P) = o.e\n",
                "private value e cannot override value e in class B",
            ),
        ],
        &[
            &format!("{base}class D extends B:\n  private val p: Int = super.p\n"),
            &format!("{base}class D extends B:\n  private def p(x: Int): Int = x\n"),
            "class B(val c: Int)\nclass P(c: Int) extends B(1):\n  def m = c\n",
        ],
    );
}

#[test]
fn private_term_of_an_intersection_side_accessible_where_selected_is_not_dropped() {
    let b = "trait B:\n  def m: Int = 7\n  type W = Boolean\n";
    check(
        &[(
            &format!("class A:\n  private def m: String = \"A\"\n  def t(ab: B & A): Any = ab.m\n{b}"),
            "unsupported intersection member of an intersected type",
        )],
        &[
            &format!(
                "class A:\n  private def m: String = \"A\"\n{b}object O:\n  def t(ab: B & A): Int = ab.m\n"
            ),
            &format!("class A:\n  private type W = String\n  def t(ab: A & B): ab.W = true\n{b}"),
        ],
    );
}

#[test]
fn overrides_differing_in_extension_or_marks_are_e164_errors() {
    let ext = "class A:\n  def f(x: Int)(y: Int): Int = 0\n  extension (x: Int) def g(y: Int): Int = 1\n";
    check(
        &[
            (
                &format!("{ext}class B extends A:\n  extension (x: Int) override def f(y: Int): Int = 1\n"),
                "is an extension method, cannot override a normal method",
            ),
            (
                &format!("{ext}class B extends A:\n  override def g(x: Int)(y: Int): Int = 0\n"),
                "is a normal method, cannot override an extension method",
            ),
            (
                "import scala.annotation.experimental\ntrait A:\n  def f: Int\ntrait B extends A:\n  @experimental\n  def f: Int = 4\n",
                "method f of type => Int may not override non-experimental member",
            ),
            (
                "import scala.annotation.publicInBinary\nclass A:\n  @publicInBinary def f(): Unit = ()\nclass B extends A:\n  override def f(): Unit = ()\n",
                "method f of type (): Unit also needs to be declared with @publicInBinary",
            ),
        ],
        &[
            "import scala.annotation.publicInBinary\nclass A:\n  @publicInBinary def f(): Unit = ()\nclass B extends A:\n  @publicInBinary override def f(): Unit = ()\n",
        ],
    );
}

#[test]
fn classes_extending_java_enum_by_hand_are_e157_errors_at_the_name() {
    let class = "class E extends java.lang.Enum[E](\"x\", 0)\n";
    let Some(Err(Fallback::Errors(d))) = typed(class) else {
        assert!(universe().is_none(), "no errors for {class}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(157));
    assert_eq!(first.offset, Some(class.find('E').expect("the name") as u32));
    check(
        &[
            (class, "class E cannot extend java.lang.Enum: only enums defined with the enum syntax can"),
            (
                "object O extends java.lang.Enum[O.type](\"y\", 1)\n",
                "object O cannot extend java.lang.Enum: only enums defined with the enum syntax can",
            ),
        ],
        &["enum F extends java.lang.Enum[F]:\n  case A, B\n"],
    );
}

#[test]
fn conversions_to_a_match_alias_that_does_not_reduce_apply_with_nothing_or_the_alias() {
    let m = "import scala.language.implicitConversions\ntype M[X] = X match\n  case Int => String\n";
    check(
        &[(&format!("{m}def k[X](x: X): M[X] = 1\n"), "Required: M[X]\n\nNote: a match type")],
        &[
            &format!("{m}given Conversion[Int, Nothing] = _ => ???\ndef k[X](x: X): M[X] = 1\n"),
            &format!("{m}given [X]: Conversion[Int, M[X]] = _ => ???\ndef k[X](x: X): M[X] = 1\n"),
        ],
    );
}

#[test]
fn function_arguments_of_another_arity_using_their_parameters_are_not_retried_on_a_view() {
    let zip3 = "val xs: List[Int] = List(1)\ndef f = xs.lazyZip(xs).lazyZip(xs)";
    check(
        &[(
            &format!("{zip3}.map(x => x match {{ case (x, y, z) => x + y + z }})\n"),
            "Wrong number of parameters, expected: 3",
        )],
        &[&format!("{zip3}.map(x => 1)\n"), &format!("{zip3}.map((x: (Int, Int, Int)) => x._1)\n")],
    );
}

#[test]
fn function_arguments_of_another_arity_with_errors_only_at_the_top_are_retried_on_a_view() {
    let query = "class Box[T] { def name: String = \"box\" }
trait Query[T] { def map[P](f: Box[T] => P): String = \"member\" }
object Query {
  extension [A, B](q: Query[(A, B)]) def map[P](f: (Box[A], Box[B]) => P): String = \"two\"
}
val two = new Query[(Int, String)] {}
def f: String = two.map";
    let refused = "Wrong number of parameters, expected: 1";
    check(
        &[
            (&format!("{query}((a, b) => {{ val c = a; c.name }})\n"), refused),
            (&format!("{query}((a, b) => a match {{ case _ => 1 }})\n"), refused),
            (&format!("{query}((a, b) => Some(a).map(x => x.name))\n"), refused),
        ],
        &[
            &format!("{query}((a, b) => a.name + b.name)\n"),
            &format!("{query}((a, b) => {{ println(a); 1 }})\n"),
            &format!("{query}((a, b) => a match {{ case c: Box[?] => 1 }})\n"),
            &format!("{query}((a, b) => Some(a).map(x => 1))\n"),
        ],
    );
}

#[test]
fn overrides_of_objects_and_concrete_inline_methods_are_e164_errors() {
    check(
        &[
            (
                "class A:\n  object X\nclass B extends A:\n  override def X: Nothing = ???\n",
                "error overriding object X in class A;\n  method X of type => Nothing cannot override final member object X in class A",
            ),
            (
                "class A:\n  inline def f: Int = 1\nclass B extends A:\n  override def f: Int = 2\n",
                "error overriding method f in class A of type => Int;\n  method f of type => Int cannot override final member method f in class A",
            ),
        ],
        &[],
    );
}

#[test]
fn values_are_not_discarded_for_an_abstract_type_bounded_by_unit() {
    check(
        &[
            ("trait A:\n  type U <: Unit\n  def b: U = 1\n", "Found:    (1 : Int)\nRequired: A.this.U"),
            ("class P[V <: Unit]:\n  def b: V = 1\n", PLAIN_MISMATCH),
        ],
        &["type U = Unit\ndef b: U = 1\n", "trait A:\n  type U = Unit\n  def b: U = 1\n"],
    );
}

#[test]
fn implicits_whose_open_type_grows_with_the_search_diverge() {
    check(
        &[(
            "trait Monad[F[_]] { def foo[A](fa: F[A]): Unit = {} }
class Bla[F[_], A]
object Test {
  type Id[A] = A
  val bla: Bla[Id, Unit] = ???
  implicit def blaMonad[F[_]: Monad, S]: Monad[({type L[X] = Bla[F, X]})#L] = ???
  blaMonad.foo(bla)
}\n",
            "No given instance of type Monad[",
        )],
        &[],
    );
}

/// Type parameters `L1 >: L <: In1` forwarded to a method of the same bounds are inferred; given
/// explicitly without the lower bound, they are E057 at the argument, inferred E007 at the value
/// argument.
#[test]
fn forwarded_type_parameters_with_a_lower_bound_and_a_parameter_upper_bound() {
    let sink = "final class Sink[-In, +L](val n: Int) {\n  def <*>[In1 <: In, L1 BOUNDS](that: Sink[In1, L1]): \
                Sink[In1, L1] =\n    CALL\n  def zip[In1 <: In, L1 >: L <: In1](that: Sink[In1, L1]): Sink[In1, L1] = \
                that\n}\n";
    let forwarded = sink.replace("BOUNDS", ">: L <: In1").replace("CALL", "zip(that)");
    check(&[], &[&forwarded]);
    let unbounded = sink.replace("BOUNDS", "<: In1").replace("CALL", "zip[In1, L1](that)");
    let inferred = sink.replace("BOUNDS", "<: In1").replace("CALL", "zip(that)");
    check_codes(&[(&unbounded, &[(57, "L1](that)")]), (&inferred, &[(7, "that)")])]);
}

#[test]
fn type_arguments_outside_the_bounds_of_their_parameters() {
    let upper = "Type argument Int does not conform to upper bound AnyRef";
    check(
        &[
            ("type V[A <: AnyRef] = List[A]\nval v: V[Int] = List(1)\n", upper),
            (
                "type H[F[X] <: Seq[X]] = F[Int]\nval h: H[Option] = Some(1)\n",
                "Type argument Option does not conform to upper bound Seq",
            ),
            ("class B[A <: AnyRef](a: A)\nval b: B[Int] = null\n", upper),
            (
                "class L[A >: Int]\nval l: L[String] = null\n",
                "Type argument String does not conform to lower bound Int",
            ),
            (
                "class B[A <: AnyRef, C <: A]\nval w: B[?, Int] = null\n",
                "Type argument Int does not conform to upper bound B[?, Int]#A",
            ),
            (
                "class G[A, C <: List[A]]\nval i: G[? <: Int, List[Int]] = null\n",
                "Type argument List[Int] does not conform to upper bound List[G[? <: Int, List[Int]]#A]",
            ),
            (
                "class K[A, C >: A]\nval b: K[?, String] = null\n",
                "Type argument String does not conform to lower bound K[?, String]#A",
            ),
            (
                "class B[A <: AnyRef]\ndef f[T](x: Any) = x match\n  case _ => val b: B[T] = null; b\n",
                "Type argument T does not conform to upper bound AnyRef",
            ),
            ("def g[A <: AnyRef](a: A) = a\ndef m = g[Int](1)\n", upper),
            ("class B[A <: AnyRef]\ndef k = new B[Int]\n", upper),
            ("import caps.Pure\nclass E[A <: Pure & AnyRef]\nval e: E[Int] = null\n", upper),
            (
                "def g[A >: Int](a: A) = a\ndef m = g[String](\"\")\n",
                "Type argument String does not conform to lower bound Int",
            ),
            (
                "import scala.Tuple.IsMappedBy\ndef test0[F[_], T: IsMappedBy[F]]: Unit = ()\n",
                "Type argument T does not conform to upper bound Tuple",
            ),
            (
                "type Lt = [A] =>> [B <: A] =>> List[B]\ndef test3[T: Lt[String]]: Unit = ()\n",
                "Type argument T does not conform to upper bound String",
            ),
        ],
        &[
            "import scala.Tuple.IsMappedBy\ndef test1[F[_], T <: Tuple: IsMappedBy[F]]: Unit = ()\ntype Lt = [A] =>> [B <: A] =>> List[B]\ndef test2[T <: String: Lt[String]]: Unit = ()\n",
            "class B[A <: AnyRef, C <: A]\nval b: B[? >: String, String] = null\nval d: B[? <: Int, ?] = null\nval j: B[?, ? <: Int] = null\n",
            "class H[A <: String, C >: A]\nval a: H[?, String] = null\n",
            "class F[A <: F[A, C], C]\nval f: F[?, Int] = null\n",
            "trait BS[T, S <: BS[T, S]]\nclass O { def f[S <: BS[?, S]](s: S): S = s }\n",
            "def g[A <: AnyRef](a: A) = a\ndef g(a: Int) = a\ndef m = g(1)\n",
            "import caps.Pure\ndef foo[C <: Pure]() = ()\ndef bar[T, C <: Iterable[T] & Pure]() = ()\ndef test =\n  foo[Int]()\n  bar[Int, List[Int]]()\n",
            "import caps.Pure\nclass C[A <: Pure]\nval c: C[Int] = null\nclass D[A <: Pure & AnyVal](a: A)\nval d = new D[Int](1)\n",
            "class C[A <: C[A]]\nclass D extends C[D]\nval c: C[D] = new D\n",
            "type V[A <: AnyRef] = List[A]\nval v: V[String] = Nil\n",
            "class B[A <: AnyRef]\nval b: B[?] = null\nval n: B[Nothing] = null\n",
            "type H[F[X] <: Seq[X]] = F[Int]\nval h: H[List] = Nil\n",
            "class L[A >: Int]\nval l: L[Any] = null\n",
            "class B[A <: AnyRef]\ndef f(x: Any) = x match\n  case _: B[Int] @unchecked => 1\n  case _ => 2\n",
            "class O { type T; class I[A <: T] }\ndef g(o: O { type T = String }): o.I[String] = null\n",
            "val q: java.util.concurrent.LinkedBlockingQueue[Int] = null\n",
            "sealed trait P[T]\ncase class C1[T <: String](c1: T) extends P[T]
def test[T](p: P[T], t: T): Unit = p match
  case C1(_) => new C1[T](t)
  case _ => ()\n",
        ],
    );
}

/// An extractor whose inferred type argument is outside its bounds is E057, also in a pattern of a
/// value definition or a generator.
#[test]
fn extractors_with_inferred_type_arguments_outside_their_bounds() {
    let x = "trait T[L, U] {\n  object X { def unapply[A >: L <: U](a: A): Some[U] = Some(a) }\n";
    let codes = |body: &str, at: &str| check_codes(&[(&format!("{x}{body}\n}}\n"), &[(57, at)])]);

    codes("  def f(l: L): U = l match { case X(u) => u }", "X(u)");
    codes("  def f(l: L): Option[U] = (l, 1) match { case (X(u), _) => Some(u) }", "X(u)");
    codes("  val f: PartialFunction[L, U] = { case X(u) => u }", "X(u)");
    codes("  def f(l: L): U = { val X(u) = l: @unchecked; u }", "X(u)");
    codes("  def f(l: L): List[U] = for X(u) <- List(l) yield u", "X(u)");
    check(
        &[],
        &["object X { def unapply[A >: Int <: AnyVal](a: A): Option[A] = Some(a) }
def f(i: Int): AnyVal = i match { case X(a) => a }\n"],
    );
}

#[test]
fn inferred_types_with_arguments_outside_their_bounds() {
    let contra = "class Contra[-T >: Null]\n";
    check(
        &[
            (
                &format!("{contra}def foo =\n  class A\n  new Contra[A]\nval x = foo\n"),
                "Type argument Nothing does not conform to lower bound Null in inferred type Contra[Nothing]",
            ),
            (
                &format!("{contra}def foo =\n  class A\n  Option(new Contra[A])\n"),
                "Type argument Nothing does not conform to lower bound Null in subpart Contra[Nothing] of \
                 inferred type Option[Contra[Nothing]]",
            ),
            (
                "trait Ord[T <: Ord[T]]\ncase class A(i: Int) extends Ord[A]\ncase class B(i: Int) extends Ord[B]\n\
                 def f = if A(1).i == 1 then A(1) else B(2)\n",
                "Type argument  >: A & B <: A | B does not overlap with upper bound Ord[Ord[? >: A & B <: A | B]#T] \
                 in inferred type Ord[? >: A & B <: A | B]",
            ),
        ],
        &[&format!(
            "{contra}def foo =\n  class A\n  new Contra[A]\n  1\nval bar = new Contra[String]\n\
             def baz: Contra[Null] =\n  class A\n  new Contra[A]\n"
        )],
    );
}

/// A given whose type argument is bounded by two abstract types fits their lower bound, which is
/// then checked against the upper bound after typing (E057), so `NotGiven` of it fails (E172).
#[test]
fn givens_bounded_by_two_abstract_types_fit_unchecked() {
    let not_given = "import scala.util.NotGiven\ntrait T[L, U] {\n  trait TC[A]\n  \
        given lo[A >: L <: U]: TC[A] = new TC[A] {}\n  \
        def m(using NotGiven[TC[L]]): String = \"none\"\n  def n: String = m\n}\n";
    let given = |bounds: &str| {
        format!(
            "trait T[L, U] {{\n  trait TC[A] {{ def get(l: L): A }}\n\
             given lo[A {bounds}]: TC[A] = new TC[A] {{ def get(l: L): A = l }}\n\
             def m(using tc: TC[L]): TC[L] = tc\n  def n(l: L): L = m.get(l)\n}}\n"
        )
    };
    check_codes(&[(not_given, &[(172, "\n}")]), (&given(">: L <: U"), &[(57, ".get")])]);
    check(&[], &[&given(">: L")]);
}

/// A given with a `using` clause whose result fits only once its type variable is instantiated
/// does not fit, so `NotGiven` of it holds and a given of lower priority is taken.
#[test]
fn givens_with_using_clauses_bounded_by_two_abstract_types_do_not_fit() {
    let program = |using: &str| {
        format!(
            "import scala.util.NotGiven\ntrait TC[A] {{ def name: String }}\n\
             trait Show[A] {{ def show: String }}\ntrait T[L, U] {{\n  object Lib {{\n    \
             given lo[A >: L <: U](using s: Show[{using}]): TC[A] = new TC[A] {{ def name = s.show }}\n  }}\n  \
             given showL: Show[L] = new Show[L] {{ def show = \"showL\" }}\n  \
             def o: String = {{\n    given direct: TC[L] = new TC[L] {{ def name = \"direct\" }}\n    \
             import Lib.given\n    summon[TC[L]].name\n  }}\n  \
             def m(using NotGiven[TC[L]]): String = \"none\"\n  \
             def p: String = {{\n    import Lib.given\n    m\n  }}\n}}\n"
        )
    };
    check(&[], &[&program("A"), &program("L")]);
}

#[test]
fn higher_kinded_abstract_types_applied_to_wildcards() {
    let error = "unreducible application of higher-kinded type";
    check(
        &[
            ("type W[G[_], F[_] <: G[?], X] = F[X]\n", error),
            ("def f[F[_]](x: F[?]) = x\n", error),
            ("trait X { type G[A]; val g: G[?] }\n", error),
            ("import scala.compiletime.ops.int.+\nval p: +[?, 1] = ???\n", error),
            ("object A:\n  opaque type O[X] = List[X]\n  val o: O[?] = List(1)\n", error),
            ("object A:\n  opaque type O[X] = List[X]\ndef f(o: A.O[?]) = o\n", error),
            ("object A:\n  opaque type P[+X] <: Seq[X] = List[X]\ndef f(p: A.P[?]) = p\n", error),
            ("def f(x: IArray[?]) = x\n", error),
            ("val x: ([X] =>> List[List[X]])[?] = Nil\n", error),
            ("type CC[X] = List[Seq[X]]\nval y: CC[?] = Nil\n", "type [X] =>> List[Seq[X]] to"),
            ("type P[X] = Map[X, X]\nval m: P[?] = Map()\n", "type [X] =>> Map[X, X] to"),
            (
                "class C[T]\ntype D[X] <: C[X]\ntype DD = [X] =>> D[D[X]]\nval z: DD[?] = ???\n",
                "type [X] =>> D[D[X]] to",
            ),
        ],
        &[
            "type L[X] = List[X]\nval a: L[?] = Nil\ntype M[X] = Map[X, Int]\nval b: M[?] = Map()\n\
             val e: Option[([X] =>> Either[X, Int])[?]] = None\nval h = List(List(1)).head\n",
            "type W[G[_], F[_] <: G[Int], X] = F[X]\n",
            "def f[F[_]](x: F[Int]) = x\n",
            "import scala.compiletime.ops.int.S\nval s: S[?] = ???\n",
            "object A:\n  opaque type O[X] = List[X]\ndef g(x: Any) = x match\n  case _: A.O[?] => 1\n  case _ => 2\n",
        ],
    );
}

#[test]
fn type_definitions_referring_to_themselves_in_their_parameter_bounds() {
    check(
        &[
            ("type T = [A <: T] =>> Int\n", "Cyclic reference involving type T"),
            ("type U[A <: U[Int]] = Int\n", "Cyclic reference involving type U"),
            ("type U[A >: U[Int]] = Int\n", "Cyclic reference involving type U"),
            ("type U[A <: Option[U[Int]]] = Int\n", "Cyclic reference involving type U"),
            ("trait X { type U[A <: U[Int]] }\n", "Cyclic reference involving type U"),
            ("type T = [A <: List[T]] =>> Int\n", "Cyclic reference involving type T"),
            ("trait X { type U[A <: { def f: U[Int] }] }\n", "Cyclic reference involving type U"),
            ("trait X { type U[F[B <: U[Int]]] }\n", "Cyclic reference involving type U"),
            ("trait X { type U[A <: X.this.U[Int]] }\n", "Cyclic reference involving type U"),
            ("object O { type U[A <: O.U[Int]] = Int }\n", "Cyclic reference involving type U"),
            ("class K { type U[A <: K#U[Int]] = Int }\n", "Found:    K\nRequired: ?{ U: ? }"),
            ("class K { type U = [A <: K#U[Int]] =>> Int }\n", "Found:    K\nRequired: ?{ U: ? }"),
        ],
        &["type U[A <: Comparable[A]] = Int\n", "class C[A <: C[A]]\n"],
    );
}

#[test]
fn cyclic_references_in_parameter_bounds_are_reported_once_without_a_refusal() {
    let texts = [
        "type T = [A <: List[T]] =>> Int\n",
        "trait X { type U[A <: { def f: U[Int] }] }\n",
        "trait X { type U[F[B <: U[Int]]] }\n",
        "class K { type U[A <: K#U[Int]] = Int }\n",
        "class K2 { type U = [A <: K2#U[Int]] =>> Int }\n",
    ];
    for text in texts {
        let Some(Err(Fallback::Errors(d))) = typed_by(text, Units::default()) else {
            assert!(universe().is_none(), "no errors for {text}");
            return;
        };
        assert_eq!(d.items.len(), 1, "{text}");
    }
}

#[test]
fn bounds_and_wildcard_errors_are_at_dottys_positions() {
    let cases = [
        ("type U[A <: U[Int]] = Int\n", "U[Int]", 46),
        ("type T = [A <: T] =>> Int\n", "T] =>>", 46),
        ("type T = [A <: List[T]] =>> Int\n", "T]] =>>", 46),
        ("trait X { type U[A <: { def f: U[Int] }] }\n", "U[Int] }", 46),
        ("trait X { type U[F[B <: U[Int]]] }\n", "U[Int]]]", 46),
        ("class B[A <: AnyRef]\nval b: B[Int] = null\n", "Int]", 57),
        ("class B[A <: AnyRef, C <: A]\nval w: B[?, Int] = null\n", "Int]", 57),
        ("def g[A <: AnyRef](a: A) = a\ndef m = g[Int](1)\n", "Int](1)", 57),
        ("class B[A <: AnyRef]\ndef k = new B[Int] // end\n", " // end", 57),
        ("class B[A <: AnyRef]\ndef f[T](x: Any) = x match\n  case _ => val b: B[T] = null; b\n", "T] =", 57),
    ];
    for (text, at, code) in cases {
        let Some(Err(Fallback::Errors(d))) = typed(text) else {
            assert!(universe().is_none(), "no errors for {text}");
            return;
        };
        let first = d.unique()[0];
        let point = text.find(at).expect("the point") as u32;
        assert_eq!(first.id.map(|id| id.code.number()), Some(code), "{text}");
        assert_eq!((first.start, first.end, first.offset), (point, point, Some(point)), "{text}");
    }
    let spans = [
        ("object A:\n  opaque type O[X] = List[X]\n  val o: O[?] = List(1)\n", "O[?]", 43),
        ("class K2 { type U = [A <: K2#U[Int]] =>> Int }\n", "K2", 7),
    ];
    for (text, at, code) in spans {
        let Some(Err(Fallback::Errors(d))) = typed(text) else {
            assert!(universe().is_none(), "no errors for {text}");
            return;
        };
        let first = d.unique()[0];
        let start = text.rfind(at).expect("the tree") as u32;
        assert_eq!(first.id.map(|id| id.code.number()), Some(code), "{text}");
        assert_eq!((first.start, first.end), (start, start + at.len() as u32), "{text}");
    }
}

#[test]
fn classes_not_conforming_to_a_parent_self_type_are_e058_errors_at_the_name() {
    let text = "trait Ov { type T; def t: T }\ntrait UOv { self: Ov { type T = Seq[Int] } =>\n  def adapt: Iterable[Int] = t\n}\nclass COv extends Ov with UOv { type T = Lst; def t = List(5) }\ntype Lst = List[Int]\n";
    let Some(Err(Fallback::Errors(d))) = typed(text) else {
        assert!(universe().is_none(), "no errors for {text}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(58));
    assert_eq!(first.offset, Some(text.find("COv").expect("the name") as u32));
    let error = "illegal inheritance: self type COv of class COv does not conform to self type Ov{type T = Seq[Int]}\nof parent trait UOv";
    check(&[(text, error)], &[&text.replace("Seq[Int] }", "Lst }")]);
    let mismatch = "Found:    (1 : Int)\nRequired: String";
    assert_eq!(outcome(&format!("{text}val s: String = 1\n")), Err(mismatch.to_owned()));
    let forward = format!("{text}def g = {{ def f = x; val y = f; val x = 1; y }}\n");
    assert_eq!(outcome(&forward), Err(error.to_owned()));
}

#[test]
fn forward_references_over_a_value_are_e039_errors_naming_the_lines() {
    let text = "@main def Test(): Unit =\n  def f = x\n  val y = f\n  val x = 1\n  println(y)\n";
    let Some(Err(Fallback::Errors(d))) = typed(text) else {
        assert!(universe().is_none(), "no errors for {text}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(39));
    assert_eq!(first.offset, Some(text.find("x\n").expect("the reference") as u32));
    let error = "forward reference to x (defined on line 4) extends over the definition of y (on line 3)";
    assert_eq!(outcome(text), Err(error.to_owned()));
    let own = "object A:\n\n  def g: Int =\n    def f: Int = x\n    val x: Int = f\n    x\n";
    let error = "forward reference to x extends over the definition of x (on line 5)";
    assert_eq!(outcome(own), Err(error.to_owned()));
}

#[test]
fn type_members_named_as_classes_of_the_self_type_are_e069_errors() {
    let lib = "trait A { class C; trait T; type U; object O }\n";
    check(
        &[
            (
                "trait A { class C; trait T; type U; object O }\ntrait B { self: A => class C }\n",
                "class C cannot have the same name as class C in trait A -- cannot define class member with \
                 the same name as a class member in self reference self.",
            ),
            (
                "trait A { class C; trait T; type U; object O }\ntrait B { this: A => type T = Int }\n",
                "type T cannot have the same name as trait T in trait A -- cannot define type member with the \
                 same name as a trait member in self reference _.",
            ),
            (
                "trait A { class C; trait T; type U; object O }\ntrait B { s: A => object O }\n",
                "object O cannot have the same name as object O in trait A",
            ),
            (
                "trait A { class C }\ntrait A2 { class C }\ntrait B { self: A & A2 => type C = Int }\n",
                "type C cannot have the same name as class C in trait A2",
            ),
        ],
        &[
            &format!("{lib}trait B {{ s: A => trait U; def C = 1 }}\n"),
            &format!("{lib}trait B extends A {{ s: A => }}\n"),
        ],
    );
}

#[test]
fn overloaded_refinements_not_taking_the_arguments_are_not_typed() {
    let lib = "import language.reflectiveCalls\nobject Foo {\n  val m: ({ def foo(s: String, i: Int): Int }){ def foo(a: Int): Int } = null\n";
    let refused = "unsupported overloaded structural refinement";
    check(
        &[
            (&format!("{lib}  def n = m.foo(\"a\", 1)\n}}\n"), refused),
            (
                &format!(
                    "extension (x: Any) def foo(s: String, i: Int): Int = i\n{lib}  def n = m.foo(\"a\", 1)\n}}\n"
                ),
                refused,
            ),
        ],
        &[],
    );
}

/// A refinement of a method with other parameters than a member of its name is E133.
#[test]
fn refinements_overloading_a_member() {
    let lib = "class C { def o(x: Int): Any = x; def o(x: String): Any = x; def p(x: Int): Any = x; val v: Any = 1 }\n";
    let texts = ["def o(x: Int): Int", "def p(x: String): Int", "def v(x: Int): Int", "val o: Int"]
        .map(|refinement| format!("{lib}object O {{ type A = C {{ {refinement} }} }}\n"));
    for text in &texts {
        check_codes(&[(text, &[(133, &text[text.rfind("{ ").expect("the refinement") + 6..])])]);
    }
    check(
        &[],
        &[
            &format!("{lib}object O {{ type A = C {{ def p(x: Int): Int; val v: Int }} }}\n"),
            "abstract class C { type T; def g(y: T): T }\n\
             object O { type A = C { def g(y: String): String; type T = String } }\n",
            "class C { private def o(x: String): Any = x; def o(x: Int): Any = x; private def v: Any = 1 }\n\
             object O { type A = C { def o(x: Int): Int }; type B = C { def v(x: Int): Int } }\n",
        ],
    );
}

/// `+=` on a structural variable and structural calls with a repeated argument after others.
#[test]
fn structural_assignment_operators_and_repeated_arguments() {
    let lib = "import scala.reflect.Selectable.reflectiveSelectable\n";
    let op = format!("{lib}object O {{ def f(e: AnyRef {{ var n: Int }}) = {{ e.n += 1 }} }}\n");
    let call = format!(
        "{lib}object O {{ def f(e: {{ def all(x: Int, ys: String*): Int }}): Int = e.all(1, \"a\", \"b\") }}\n"
    );
    check_codes(&[(&op, &[(8, "+= 1")]), (&call, &[(0, "\"a\"")])]);
}

/// A type member without variance in a refinement is invariant, and its variance is not lost.
#[test]
fn variances_of_refinement_type_members() {
    let mismatch = "Found";
    let method = |bounds: &str, result: &str| {
        format!(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O {{ def a[T <: {{ type G{bounds}; val g: G[Int] }}](t: T): t.G[{result}] = t.g }}\n"
        )
    };
    check(
        &[
            (&method("[X]", "Any"), mismatch),
            (&method("[-X]", "Any"), mismatch),
            (&method("[+X]", "Nothing"), mismatch),
        ],
        &[&method("[X]", "Int"), &method("[-X]", "Nothing"), &method("[+X]", "Any")],
    );
    let twice = |tpe: &str, result: &str| {
        format!(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O {{ trait C {{ type G[+X]; def g: G[Int] }}; trait D {{ type G[-X]; def g: G[Int] }}\n\
             def a(t: {tpe}): t.G[{result}] = t.g }}\n"
        )
    };
    let (co, contra) = ("{ type G[+X]; val g: G[Int] }", "{ type G[-X]; val g: G[Int] }");
    let types = [
        "C { type G[-X] }".to_owned(),
        "D { type G[+X] }".to_owned(),
        format!("{co} {{ type G[-X] }}"),
        format!("{contra} {{ type G[+X] }}"),
        format!("{contra} & {{ type G[+X] }}"),
    ];
    for tpe in &types {
        check(&[(&twice(tpe, "Nothing"), mismatch)], &[&twice(tpe, "Any")]);
    }
    check(&[], &[&twice("C { type G[X] }", "Any"), &twice(&format!("{co} {{ type G[X] }}"), "Any")]);
}

/// A type member of a refinement is no other one of it, also if neither has a symbol.
#[test]
fn type_members_of_a_refinement_differ() {
    let method = |result: &str| {
        format!(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O {{ def a(t: {{ type G[+X]; type H[+X]; val g: G[Int] }}): t.{result}[Any] = t.g }}\n"
        )
    };
    check(&[(&method("H"), "Found")], &[&method("G")]);
}

/// A sequence argument beside others of a repeated parameter or for another parameter.
#[test]
fn misplaced_sequence_arguments() {
    let lib = "def f(xs: Any*): Int = 1\ndef g(x: Any): Int = 1\n";
    let with = |call: &str| format!("{lib}val r = {call}\n");
    let beside = "it is not the only argument to be passed to the corresponding repeated parameter Any*";
    let other = "the corresponding parameter has type Any which is not a repeated parameter type";
    check(&[(&with("f(1, List(2)*)"), beside), (&with("g(List(2)*)"), other)], &[&with("f(List(2)*)")]);
}

#[test]
fn givens_of_the_block_of_an_import_are_not_searched_for_its_path() {
    let lib = "trait M:\n  type X\n  object X:\n    def foo(): X = ???\n\ntransparent inline def m(using m: M): m.type = m\n";
    let text = format!("{lib}def t =\n  given M = new M{{}}\n  import m.*\n  val x: X = X.foo()\n");
    let Some(Err(Fallback::Errors(d))) = typed_by(&text, Units::default()) else {
        assert!(universe().is_none(), "no errors for {text}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(172));
    assert_eq!(first.offset, Some(text.find(".*").expect("the path's end") as u32));
    check(
        &[],
        &[
            &format!("{lib}def t(using M) =\n  import m.*\n  val x: X = X.foo()\n"),
            &format!(
                "{lib}def t =\n  given M = new M{{}}\n  locally {{\n    import m.*\n    val x: X = X.foo()\n  }}\n"
            ),
        ],
    );
}

#[test]
fn aliases_cyclic_through_objects_are_e140_errors_at_the_name() {
    let text = "object A { type T = B.T }\nobject B { type T = A.T }\nobject Test {\n  def f(x: A.T) = x.toString\n}\n";
    let Some(Err(Fallback::Errors(d))) = typed_by(text, Units::default()) else {
        assert!(universe().is_none(), "no errors for {text}");
        return;
    };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(140));
    assert_eq!(first.offset, Some(text.find("T =").expect("the name") as u32));
}

#[test]
fn aliases_cyclic_through_objects_members_or_recursive_types_exceed_the_recursion_limit() {
    let objects = "object A { type T = (B.T, C.T) }\nobject B { type T = D.T }\nobject C { type T = D.T }\nobject D { type T = Option[A.T] }\nobject Test { def f(x: A.T) = x._1.isEmpty }\n";
    let members = "trait Ord[T]\nclass K {\n  type A <: Ord[A]\n  type B = (A, A, Inv[A])\n  type C = (B, B, E)\n  type E = Option[F]\n  type F = List[C]\n}\nclass Inv[T]\n";
    let recursive = "class i0 {\n  class i1 { type i2 }\n  val i1 = new i1()\n  type i3 = i1.i2\n  type i4 = i0 { type i1 <: i4 }\n}\n";
    let refined = "class C {\n  type X\n  type T = C { type X <: T }\n}\n";
    let bound = "class C {\n  type X\n  type T <: C { type X <: T }\n}\n";
    let self_bound = "trait Node {\n  type Self <: Node { type Self = Node.this.Self }\n}\n";
    let rejected = [objects, members, recursive, refined].map(|t| (t, "Recursion limit exceeded"));
    check(&rejected, &[bound, self_bound]);

    let Some(Err(Fallback::Errors(d))) = typed(members) else {
        assert!(universe().is_none(), "no errors for {members}");
        return;
    };
    let points: Vec<_> = d.unique().iter().map(|d| (d.start, d.end)).collect();
    let at = |name: &str| members.find(&format!("type {name} =")).expect("the alias") as u32 + 5;
    assert_eq!(points, ["C", "E", "F"].map(|n| (at(n), at(n))));
}

#[test]
fn alias_chains_deeper_than_the_cycle_check_are_not_typed_without_retrying_each_path() {
    let mut text = String::from("class C[X] {\n  type A0 = List[X]\n");
    text.extend((1..=130).map(|i| format!("  type A{i} = Option[A{}]\n", i - 1)));
    text.push_str("  def get: A130 = ???\n}\n");
    assert_eq!(outcome(&text), Err("unsupported cyclic type reference".to_owned()));
}

#[test]
fn selections_through_a_member_bounded_by_its_class_refined_by_it_are_refused_in_bounded_time() {
    let stub = "abstract class Stub { outer =>\n  type Self <: Stub { type Self <: outer.Self }\n  \
                def self: Self\n";
    let low = format!("{stub}  def low(s: Self): Stub = s.self.self.self\n}}\n");
    assert_eq!(outcome(&low), Err(format!("unsupported {}", tasty::SUBTYPES_TOO_DEEP)));
    let six = format!("{stub}  def a1(s: Self): Stub = s.self.self.self.self.self.self\n}}\n");
    assert_eq!(outcome(&six), Err(format!("unsupported {}", tasty::SUBTYPES_TOO_DEEP)));
    let up = format!(
        "{stub}  def append(name: String): Self\n  def up(s: Self): outer.Self = s.append(\"y\")\n}}\n"
    );
    assert_eq!(outcome(&up), Ok(()));
}

#[test]
fn classes_inheriting_type_members_defined_through_each_other() {
    let through_paths = "object Test6 {
  trait W { type T <: W; val t: T }
  trait X { type A = b.T; val a : A = b.t; type B <: W; val b : B }
  trait Y { type A <: W; val a : A; type B = a.T; val b = a.t }
  trait Z extends X with Y
}
";
    let aliases =
        "trait X { type A = B; type B }\ntrait Y { type A; type B = A }\ntrait Z extends X with Y\n";
    let self_types = "trait W { type A; type B }\ntrait X { z: W => type A = z.B; type B }\n\
                      trait Y { z: W => type A; type B = z.A }\ntrait Z extends X with Y\n";
    let bounds =
        "trait P { type A <: B; type B }\ntrait Q { type A; type B <: List[A] }\ntrait R extends P with Q\n";
    let joint = "trait X { type A = Int; type B }\ntrait Y { type A; type B = String }\n\
                 trait Z extends X with Y { def f(a: A): B = (a + 1).toString }\n";
    let f_bound = "trait X { type A <: Ordered[A] }\ntrait Y { type A }\ntrait Z extends X with Y\n";
    let type_param = "trait C[A] { type Repr <: C[A] }\ntrait O { type A <: Repr; type Repr }\n\
                      trait Z extends C[Int] with O\n";
    check(
        &[
            (through_paths, "cyclic reference involving type B"),
            (aliases, "cyclic reference involving type B"),
            (self_types, "cyclic reference involving type B"),
            (bounds, "cyclic reference involving type A"),
        ],
        &[joint, f_bound, type_param],
    );
    let with_body = "trait X { type A = B; type B }\ntrait Y { type A; type B = A }\n\
                     trait Z extends X with Y { def f: A = ??? }\n";
    let one_class =
        "trait C { type A <: List[B]; type B <: Ordered[A] }\ntrait D\ntrait E extends C with D\n";
    if universe().is_some() {
        let refused = |what: &str| Err(format!("unsupported cyclic inherited members {what}"));
        assert_eq!(outcome(with_body), refused("of a class with a body"));
        assert_eq!(outcome(one_class), refused("within one class"));
    }
}

#[test]
fn variable_refinements_beside_their_accessors_are_refused() {
    check(
        &[(
            "type A = Any {\n  var x : Int\n  def x_=(x: Int): Unit\n}\n",
            "unsupported refinement beside a variable it defines",
        )],
        &["type A = Any {\n  var x : Int\n  def y_=(x: Int): Unit\n}\n"],
    );
}

#[test]
fn type_members_aliased_differently_in_the_parts_of_an_intersection_are_met() {
    let parts = "trait A:\n  type T\n  type Q = T\ntrait B extends A:\n  type T = Int\n\
                 trait C extends A:\n  type T = String\n";
    let overloaded = format!(
        "{parts}def f(i: Int): String = \"int\"\ndef f(s: String): String = \"string\"\n\
         def g(x: B & C)(v: x.Q): String = f(v)\n"
    );
    let both = format!("{parts}def g(x: B & C): (x.Q, x.Q) = (1, \"s\")\n");
    check(&[(&overloaded, "mbiguous overload")], &[&both]);
}

#[test]
fn refutable_patterns_of_generators_without_case() {
    let parts =
        "sealed trait Part\ncase class Buf(n: Int) extends Part\ncase class Other(s: String) extends Part\n";
    let refutable = format!("{parts}def run(parts: Seq[Part]): Unit = for (Buf(n) <- parts) println(n)\n");
    let with_case =
        format!("{parts}def run(parts: Seq[Part]): Unit = for (case Buf(n) <- parts) println(n)\n");
    let error = "pattern's type Buf is more specialized than the right hand side expression's type Part\n\n\
                 If the narrowing is intentional, this can be communicated by adding the `case` keyword before \
                 the full pattern,\nwhich will result in a filtering for expression (using `withFilter`).";
    check(&[(&refutable, error)], &[&with_case]);
}

/// The scrutinee of a generator's refutable pattern is shown as dotty's message shows it,
/// `(x$1 : Option[?])`, each text from a single-file dotty 3.9.0 run; a type `show_user` may show
/// otherwise is refused: a bounded wildcard, `scala.collection.mutable.Buffer` (shown without
/// `scala.`), a class of an object in a package, `scala.collection.immutable.Nil.type`.
#[test]
fn refutable_generator_patterns_show_the_scrutinee_as_dotty() {
    let program = |prefix: &str, elem: &str| {
        format!(
            "{prefix}object T:\n  type Opt = Option[Int]\n  val ys: List[{elem}] = ???\n  def run(): Unit = for none @ None <- ys do ()\n"
        )
    };
    let error = |shown: &str| {
        format!(
            "pattern's type None.type does not match the right hand side expression's type (x$1 : {shown})\n\n\
             If the narrowing is intentional, this can be communicated by adding the `case` keyword before \
             the full pattern,\nwhich will result in a filtering for expression (using `withFilter`)."
        )
    };
    let shown = [
        (program("", "Option[?]"), error("Option[?]")),
        (program("", "Option[java.util.List[?]]"), error("Option[java.util.List[?]]")),
        (program("", "Opt"), error("T.Opt")),
    ];
    let refused = "unsupported refutable pattern of a type shown otherwise".to_owned();
    let in_object = "package p\nobject O:\n  class K\n";
    let refused = [
        (program("", "Option[? <: AnyRef]"), refused.clone()),
        (program("", "Option[scala.collection.mutable.Buffer[Int]]"), refused.clone()),
        (program(in_object, "Option[O.K]"), refused.clone()),
        (program("", "Option[collection.immutable.Nil.type]"), refused),
    ];
    let cases: Vec<(&str, &str)> =
        shown.iter().chain(&refused).map(|(p, e)| (p.as_str(), e.as_str())).collect();
    check(&cases, &[]);
}

#[test]
fn alternatives_are_compared_without_capturing_wildcards() {
    let classes = "class Wrap[A]\nclass Box[A] extends Wrap[A]\nval b: Box[?] = new Box[Int]\n";
    let compared =
        format!("{classes}def f(x: Box[?]): Int = 1\ndef f[T](x: Wrap[T]): Int = 2\nval r = f(b)\n");
    let captured =
        format!("{classes}def g(x: String): Int = 3\ndef g[T](x: Wrap[T]): Int = 4\nval r = g(b)\n");
    check(&[(&compared, "mbiguous overload")], &[&captured]);
}

#[test]
fn closures_whose_method_does_not_conform_to_a_single_abstract_method_are_not_typed_as_it() {
    let classes = "import java.util.function.ToIntFunction\ncase class A(n: Int)\ncase class B(n: Int)\n";
    check(
        &[
            (
                &format!("{classes}val f: ToIntFunction[B] = (_: A).n\n"),
                "Found:    A => Int\nRequired: java.util.function.ToIntFunction[B]",
            ),
            (
                &format!(
                    "{classes}val c: java.util.Comparator[B] = java.util.Comparator.comparingInt((_: A).n)\n"
                ),
                PLAIN_MISMATCH,
            ),
        ],
        &[
            &format!("{classes}val f: ToIntFunction[A] = (_: A).n\n"),
            &format!(
                "{classes}val c: java.util.Comparator[A] = java.util.Comparator.comparingInt((_: A).n)\n"
            ),
            "def test[S, T](using scala.reflect.TypeTest[S, T]): Unit = ()\ndef g = test[Any, Some[Int]]\n",
            "trait RepeatedSink { def accept(a: Any*): Unit }\nval f: RepeatedSink = (a) => println(a)\n",
        ],
    );
}

#[test]
fn closures_of_written_parameter_types_that_do_not_conform_are_e007_errors() {
    let sam = "object O:\n  trait A { def f(a: Array[? <: AnyRef]): Any }\n  def g(a: A) = a.f(Array.empty[AnyRef])\n";
    check(
        &[
            (
                &format!("{sam}  def t = g((x: Array[AnyRef]) => x.headOption)\n"),
                "Found:    Array[AnyRef] => Any\nRequired: O.A",
            ),
            ("val s: String = (x: Int) => List(x)\n", "Found:    Int => List[Int]\nRequired: String"),
            ("val s: String = (x: Int) ?=> x\n", "Found:    (Int) ?=> Int\nRequired: String"),
            (
                &format!("{sam}  def h[T](a: A, t: T) = 1\n  def t = h((x: Array[AnyRef]) => x, 1)\n"),
                "Found:    Array[AnyRef] => Any\nRequired: O.A",
            ),
        ],
        &[],
    );
}

#[test]
fn closures_against_a_function_type_refined_by_another_member_are_e007_errors_on_the_body() {
    let text = "object Foo {\n  val f0: Function0[Int]{ def foo(): Int } = () => 42\n}\n";
    let Some(Err(Fallback::Errors(d))) = typed(text) else {
        assert!(universe().is_none(), "no errors for {text}");
        return;
    };
    let [first] = d.unique()[..] else { panic!("one error for {text}") };
    assert_eq!(first.id.map(|id| id.code.number()), Some(7));
    assert_eq!(first.offset, Some(text.find("42").expect("the body") as u32));
    assert_eq!(outcome(text), Err("Found:    (42 : Int)\nRequired: R".to_owned()));
    let nothing = text.replace("42", "???");
    assert_eq!(outcome(&nothing), Err("Found:    () => R\nRequired: (() => Int){def foo(): Int}".to_owned()));
}

#[test]
fn a_type_pattern_against_a_union_of_related_classes_knows_only_what_both_need() {
    let classes = "class Box[T](var v: T)\nobject IntBox extends Box[Int](1)\n";
    for body in [
        "f[T](u: Box[T] | IntBox.type): T = u match { case b: Box[t] => b.v }",
        "f[T](u: Box[T] | IntBox.type, x: T): Unit = u match { case b: Box[t] => b.v = x }",
    ] {
        let refused = outcome(&format!("{classes}def {body}\n")).expect_err(body);
        assert!(refused.starts_with("Found: "), "{refused} for {body}");
    }
    check(
        &[],
        &[&format!(
            "{classes}def f[T](u: Box[T] | IntBox.type): Any = u match {{ case b: Box[t] => b.v }}\n"
        )],
    );
}

#[test]
fn functions_against_a_method_type_refined_by_a_member_it_lacks_are_errors() {
    let traits = "trait S { def go(a: Int): Int }\ntrait R { type Q; def go(a: Int): Int }\n\
                  def f(x: Int): Int = x\n";
    for required in ["S { type Q }", "S { type Q = Int }", "R { type Q <: String }"] {
        for function in ["f", "x => x"] {
            let text = format!("{traits}def t(s: {required}): Int = 1\ndef u = t({function})\n");
            let refused = outcome(&text).expect_err(&text);
            assert!(refused.starts_with("Found: "), "{refused} for {text}");
        }
    }
    check(&[], &[&format!("{traits}def t(s: R {{ type Q = Int }}): Int = 1\ndef u = t(f) + t(x => x)\n")]);
}

#[test]
fn mismatches_showing_values_or_objects_dotty_prints_otherwise_are_plain_e007_errors() {
    let refused = PLAIN_MISMATCH;
    check(
        &[
            ("object C10 { def n: Option[Nil.type] = ???; val h: String = n }\n", refused),
            ("object C10 { val f: String = () => Nil }\n", refused),
            ("object C10 { def q(x: Nil.type): String = x }\n", refused),
            (
                "class Foo\nobject T { val e1 = new Foo; def m(x: List[e1.type]): List[String] = x }\n",
                refused,
            ),
            (
                "object C10 { def w(k: (Int, None.type)): Int = k }\n",
                "Found:    (k : (Int, None.type))\nRequired: Int",
            ),
            (
                "object C10 { object In; def u(k: Option[In.type]): Int = k }\n",
                "Found:    (k : Option[C10.In.type])\nRequired: Int",
            ),
        ],
        &[],
    );
}

#[test]
fn mismatches_of_null_ascriptions_and_abstract_expected_types_are_e007_errors() {
    let unspecific = "\nNote that implicit conversions were not tried because the result of an implicit conversion\n\
                      must be more specific than";
    check(
        &[
            ("val n: Int = null\n", &format!("Found:    Null\nRequired: Int{unspecific} Int")),
            (
                "object A:\n  opaque type O[T] = Int\nval n: A.O[Int] = null\n",
                &format!("Found:    Null\nRequired: A.O[Int]{unspecific} A.O[Int]"),
            ),
            ("val t: String = (1: Int)\n", "Found:    Int\nRequired: String"),
            ("val b: Byte = (1: Int)\n", "Found:    Int\nRequired: Byte"),
            ("def f[T](x: Int): T = x\n", "Found:    (x : Int)\nRequired: T"),
            ("def g(x: Int): Int & String = x\n", "Found:    (x : Int)\nRequired: Int & String"),
            ("val pi: 3.14 = 3\n", "Found:    (3 : Int)\nRequired: (3.14d : Double)"),
            ("def m(x: Int): x.type = 1\n", "Found:    (1 : Int)\nRequired: (x : Int)"),
            ("def k[U <: Int](u: U): String = u\n", PLAIN_MISMATCH),
        ],
        &[
            "val n: String = null\n",
            "def h[T >: Int](x: Int): T = x\n",
            "import scala.language.implicitConversions\nclass C:\n  type T >: String\n  \
             given Conversion[Int, String] = _.toString\n  def ok(i: Int): T = i\n",
        ],
    );
    for converted in
        ["object A:\n  type T = 3f\n  val v: T = 3\n", "object A:\n  type T >: 3f\n  val v: T = 3\n"]
    {
        let got = outcome(converted);
        assert!(!got.as_ref().is_err_and(|e| e.contains("Found:")), "{converted}: {got:?}");
    }
}

/// A value of `Int | Null` is no `Int` (dotty's `tests/neg/null-anyval.scala`), and `AnyVal`, but
/// not `AnyVal | Null`, keeps dotty from searching a conversion (`adaptToSubType`,
/// `isUnderspecified`): `"s"` becomes a `StringOps` there.
#[test]
fn nullable_unions_of_value_classes_mismatch_and_only_any_val_itself_is_too_unspecific() {
    let unspecific = "\nNote that implicit conversions were not tried because the result of an implicit conversion\n\
                      must be more specific than";
    check(
        &[
            (
                "object Test:\n  val y: Int | Null = 0\n  val z0: Int = identity(y)\n",
                "Found:    (Test.y : Int | Null)\nRequired: Int",
            ),
            ("def f(y: Long | Null): Long = y\n", "Found:    (y : Long | Null)\nRequired: Long"),
            ("val a: AnyVal = \"t\"\n", &format!("Required: AnyVal{unspecific} AnyVal")),
            ("val b: AnyRef | Null = 1\n", &format!("Required: AnyRef | Null{unspecific} AnyRef | Null")),
        ],
        &["val s: AnyVal | Null = \"s\"\n", "def f(y: String | Null): String = y\n"],
    );
}

#[test]
fn mismatches_of_assignments_to_member_variables_and_of_unions_are_e007_errors() {
    check(
        &[
            (
                "class K:\n  var a: Int = 0\n  def f(): Unit = a = \"s\"\n",
                "Found:    (\"s\" : String)\nRequired: Int",
            ),
            ("def c(v: String & Long): Int = v\n", "Found:    (v : String & Long)\nRequired: Int"),
        ],
        &["class K:\n  var a: Int = 0\n  def f(): Unit = a = 1\n"],
    );
}

#[test]
fn implicit_arguments_no_implicit_supplies_are_e172_errors() {
    let summon = "parameter x of method summon in object Predef";
    let not_base = "import scala.annotation.implicitNotFound\n\
                    @implicitNotFound(\"There's no Foo1[${A}, ${B}]\")\ntrait Foo1[A, B]\n\
                    trait Bar[C, D] extends Foo1[D, C]\nobject B { val b = implicitly[Bar[Int, String]] }\n";
    let found = "trait F[A, B]\nobject Test {\n  given f[A, B](using A, B): F[A, B] = ???\n  \
                 val x = summon[F[Int, Unit]]\n}\n";
    let found_msg = format!(
        "No given instance of type F[Int, Unit] was found for {summon}.\nI found:\n\n    \
         Test.f[Int, Unit](/* missing */summon[Int], ???)\n\nBut no implicit values were found that match type Int."
    );
    check(
        &[
            (
                "object A { val x = implicitly[List[Boolean]] }\n",
                "No given instance of type List[Boolean] was found for parameter e of method implicitly in object Predef",
            ),
            (
                "object A { val e = summon[0.0 =:= -0.0] }\n",
                "Cannot prove that (0.0d : Double) =:= (-0.0d : Double).",
            ),
            (
                "object A {\n  def f(using i: Int) = i\n  val y = f\n}\n",
                "No given instance of type Int was found for parameter i of method f in object A",
            ),
            (
                "object A {\n  ((x: Int) ?=> x): (Int ?=> Int)\n}\n",
                "No given instance of type Int was found for parameter of (Int) ?=> Int",
            ),
            (not_base, "There's no Foo1[String, Int]"),
            (
                "package p\nclass C\nobject O { val c = summon[C] }\n",
                &format!("No given instance of type p.C was found for {summon}"),
            ),
            (found, &found_msg),
            (
                "import scala.util.NotGiven\nobject N {\n  given Int = 1\n  val n = summon[NotGiven[Int]]\n}\n",
                &format!("No given instance of type scala.util.NotGiven[Int] was found for {summon}"),
            ),
            (
                "import scala.util.NotGiven\nobject N { val n = summon[NotGiven[Int ?=> String]] }\n",
                "unsupported NotGiven of a context function",
            ),
            (
                "import scala.util.NotGiven\nimport scala.deriving.Mirror\ncase class P(a: Int)\n\
                 trait Show[T]\nobject Show {\n\
                 given no: [T] => NotGiven[Mirror.Of[T]] => Show[T] = new Show[T] {}\n\
                 given yes: [T] => (m: Mirror.Of[T]) => Show[T] = new Show[T] {}\n}\n\
                 object N { val n = summon[Show[P]] }\n",
                "Ambiguous given instances: both given instance no in object Show and given instance yes",
            ),
        ],
        &[
            "import scala.util.NotGiven\nimport scala.deriving.Mirror\ncase class P(a: Int)\n\
             object N { val n = summon[NotGiven[Mirror.Of[P]]] }\n",
            "object A {\n  given Int = 1\n  def f(using i: Int) = i\n  val y = f\n}\n",
            "object A { val e = summon[1 =:= 1] }\n",
            "trait F[A, B]\nobject Ok {\n  given Int = 1\n  given Unit = ()\n  \
             given g[A, B](using A, B): F[A, B] = ???\n  val x = summon[F[Int, Unit]]\n}\n",
        ],
    );
    let dependent = "class I\nval c: (i: I) ?=> i.type = x ?=> x\nval i = c\n";
    let got = outcome(dependent);
    assert!(!got.as_ref().is_err_and(|e| e.contains("method apply")), "{dependent}: {got:?}");
}

#[test]
fn a_sole_candidate_outside_its_bounds_does_not_match_and_package_members_are_located() {
    let bounded = "trait Tag[T]\nobject Tag { implicit def mat[T <: Product]: Tag[T] = ??? }\nclass C\n\
                   object E {\n  def f[T](implicit t: Tag[T]) = 1\n  val x = f[C]\n}\n";
    let bounded_msg = "No given instance of type Tag[C] was found for parameter t of method f in object E.\n\
                       I found:\n\n    Tag.mat[T]\n\nBut method mat in object Tag does not match type Tag[C].";
    let packaged =
        "package a.b\nclass K\npackage object c { def h(using x: K) = 1 }\nobject M { val z = c.h }\n";
    let packaged_msg =
        "No given instance of type a.b.K was found for parameter x of method h in package a.b.c";
    check(&[(bounded, bounded_msg), (packaged, packaged_msg)], &[]);

    let lower = "trait Tag[T]\nobject Tag { implicit def mat[T >: Null]: Tag[T] = ??? }\n\
                 object E {\n  def f[T](implicit t: Tag[T]) = 1\n  val x = f[Int]\n}\n";
    if universe().is_some() {
        let got = outcome(lower).expect_err(lower);
        assert!(!got.contains("Tag.mat[T]"), "{got}");
    }
}

#[test]
fn mirrors_the_compiler_fails_to_synthesize_are_e172_errors() {
    let failed = |tpe: &str| {
        format!(
            "No given instance of type {tpe} was found for parameter x of method summon in object Predef. \
             Failed to synthesize an instance of type {tpe}:"
        )
    };
    let of_t = failed("scala.deriving.Mirror.Of[T]");
    let product = failed("scala.deriving.Mirror.ProductOf[P]");
    let union = failed("scala.deriving.Mirror.Of[V[Int] | W[Int]]");
    check(
        &[
            (
                "trait T\nobject B { val m = summon[scala.deriving.Mirror.Of[T]] }\n",
                &format!(
                    "{of_t}\n\t* trait T is not a generic product because it is not a case class\n\t\
                     * trait T is not a generic sum because it is not a sealed trait"
                ),
            ),
            (
                "case class P(i: Int)(j: Int)\nobject B { val p = summon[scala.deriving.Mirror.ProductOf[P]] }\n",
                &format!(
                    "{product} class P is not a generic product because it takes more than one parameter list"
                ),
            ),
            (
                "class U[+X]\nclass V[+X] extends U[X]\nclass W[+X] extends U[X]\n\
                 object B { val u = summon[scala.deriving.Mirror.Of[V[Int] | W[Int]]] }\n",
                &format!(
                    "{union}\n\t* type `V[Int] | W[Int]` is not a generic product because its subpart `V[Int] | W[Int]` \
                     is a top-level union type.\n\t* type `V[Int] | W[Int]` is not a generic sum because its subpart \
                     `V[Int] | W[Int]` is a top-level union type."
                ),
            ),
        ],
        &["case class Q(i: Int)\nobject B { val m = summon[scala.deriving.Mirror.Of[Q]] }\n"],
    );
}

#[test]
fn implicit_arguments_a_library_object_may_supply_are_e172_errors() {
    let suggested = "object T {\n  def f(using ec: scala.concurrent.ExecutionContext) = ec\n  val a = f\n}\n";
    check(&[(suggested, "Cannot find an implicit ExecutionContext. You might add")], &[]);
}

#[test]
fn missing_dynamic_methods_are_e008_errors() {
    let foo = "import scala.language.dynamics\nclass Foo extends scala.Dynamic\n";
    let cause = "is not a member of Foo\npossible cause: maybe a wrong Dynamic method signature?";
    check(
        &[
            (&format!("{foo}object T:\n  new Foo().baz\n"), &format!("value selectDynamic {cause}")),
            (&format!("{foo}object T:\n  new Foo().baz(1)\n"), &format!("value applyDynamic {cause}")),
            (
                &format!("{foo}object T:\n  new Foo().baz(a = 1)\n"),
                &format!("value applyDynamicNamed {cause}"),
            ),
            (&format!("{foo}object T:\n  new Foo().baz = 1\n"), &format!("value updateDynamic {cause}")),
            (
                &format!("{foo}object T:\n  new Foo().selectDynamic(\"baz\")\n"),
                &format!("value selectDynamic {cause}"),
            ),
            (
                &format!("{foo}object T:\n  new Foo().baz(\"1\" -> 2)\n"),
                &format!("value applyDynamic {cause}"),
            ),
        ],
        &[],
    );
}

#[test]
fn constructors_of_abstract_types_are_errors() {
    let text = "class Test[T]:\n  type U <: T\n  new T\n  new U()\n";
    check(&[(text, "T does not have a constructor\nTest.this.U does not have a constructor")], &[]);
    let got = outcome(text);
    assert!(!got.as_ref().is_err_and(|e| e.contains("abstract")), "{got:?}");
}

#[test]
fn news_of_abstract_types_bounded_by_classes_are_e170_errors() {
    check(
        &[
            ("abstract class B\nclass A:\n  type T <: B\n  def f = new T\n", "A.this.T is not a class type"),
            ("class B\nobject M:\n  def f[T <: B] = new T\n", "T is not a class type"),
            ("object M:\n  def f[T <: Matchable] = new T\n", "unsupported member not found"),
        ],
        &[],
    );
}

#[test]
fn erased_types_in_double_definitions_keep_using_clauses() {
    check(
        &[(
            "class W:\n  def f(x: Int): Int = 1\n  def f(using x: Int): Int = 2\n",
            "have the same type (using x: Int): Int after erasure.",
        )],
        &[],
    );
}

#[test]
fn inaccessible_members_are_e173_errors() {
    check(
        &[
            (
                "object B:\n  private val p = 1\n  protected[B] def q = 1\nobject M:\n  val x = B.p\n",
                "value p cannot be accessed as a member of B.type from object M.\n  \
                 private value p can only be accessed from object B.",
            ),
            (
                "object B:\n  protected[B] def q = 1\nobject M:\n  val x = B.q\n",
                "method q cannot be accessed as a member of B.type from object M.\n  \
                 protected[B] method q can only be accessed from object B.",
            ),
            (
                "class C:\n  protected def r = 1\nclass D:\n  def f(c: C) = c.r\n",
                "method r cannot be accessed as a member of (c : C) from class D.\n  \
                 protected method r can only be accessed from class C or one of its subclasses.",
            ),
            (
                "class C:\n  private def r = 1\nobject M:\n  def f = (new C).r\n",
                "method r cannot be accessed as a member of C from object M.\n  \
                 private method r can only be accessed from class C.",
            ),
        ],
        &[],
    );
}

/// An argument that fits its parameter for no instance of the type variables in the parameter's type
/// is a type mismatch, also in code only checked (dotty's tests/neg/i21535).
#[test]
fn arguments_that_fit_no_instance_of_their_parameter_type_are_mismatches() {
    let defs = "class A[D](var f: D) { def m2(p1: D = f, p2: D = f): Unit = {} }\n\
                def m1(): A[Short] = new A(10)\nval p = 10.toShort\n";
    let call = |of: &str| format!("(if (true) then new A({of}) else m1()).m2(p1 = p)");
    let refused = format!("{defs}def test() = {}\n", call("66"));
    let accepted = format!(
        "{defs}def test() = {}\nval checked = scala.compiletime.testing.typeChecks(\"{}\")\n",
        call("p"),
        call("66")
    );
    check(&[(&refused, "Required: (Int | Short) & Short")], &[&accepted]);
}

/// A given `[F[_]] => N[F[Q]]` of a contravariant `N` fits no goal whose argument is a class above
/// `F[Q]` or not applied, and a tie of two of them is not solved.
#[test]
fn givens_of_a_type_constructor_variable_do_not_fit_other_arguments() {
    let defs = "trait N[-T]\nclass P; class Q extends P\nclass In[T]; class Co[+T]\n\
                class K[F[_]] extends N[F[Q]]\n";
    let refused = [
        "object O { given g: [F[_]] => N[F[Q]] = K[F](); val x: N[Co[Any]] = summon }",
        "object O { implicit def g[F[_]]: N[F[Q]] = K[F](); val x = summon[N[P]] }",
        "object O { implicit def g[F[_]]: N[F[Q]] = K[F]()\n\
         def fres[A, B](f: A => B)(using n: N[B]) = n\nval x = fres((q: Q) => 1) }",
        "object O { given g: [F[_]] => N[F[Q]] = K[F](); val x = summon[N[List[P]]] }",
        "object O { given g1: [A] => N[In[A]] = new N[In[A]] {}; given g2: [F[_]] => N[F[Q]] = K[F]()\n\
         def id[T](x: T)(using n: N[T]) = n\nval w: In[?] = In[Int](); val x = id(w) }",
    ]
    .map(|o| format!("{defs}{o}\n"));
    let refused: Vec<_> = refused.iter().map(|t| (t.as_str(), "No given instance of type")).collect();
    let accepted =
        format!("{defs}object O {{ given g: [F[_]] => N[F[Q]] = K[F](); val x = summon[N[Co[Q]]] }}\n");
    check(&refused, &[&accepted]);
}

/// An inner given of a numeric class that widens to the one searched hides an outer given of its
/// name, though it gives no value itself.
#[test]
fn givens_that_only_widen_hide_outer_ones() {
    let program = |inner: &str| {
        format!("given x: Long = 5L\nobject O {{ def f: Long = {{ given {inner} = 1; summon[Long] }} }}\n")
    };
    let missing = "No given instance of type Long";
    check(&[(&program("x: Int"), missing), (&program("x: Short"), missing)], &[&program("y: Int")]);
}

#[test]
fn bounds_propagated_too_deeply_are_refused() {
    let error = "unsupported type variable bounds propagated too deeply";
    let params: Vec<String> = (1..40).map(|i| format!("T{i} >: T{}", i - 1)).collect();
    let chain = format!("[T0 <: Int, {}]", params.join(", "));
    let chain11 =
        "[A <: Int, B >: A, C >: B, D >: C, E >: D, F >: E, G >: F, H >: G, I >: H, J >: I, K >: J]";
    let accepted = format!(
        "object T:\n  def f{chain11}(a: A, k: K) = \"chain\"\n  def f(a: Any, k: Any) = \"any\"\n  val r = f(1, 2)\n"
    );
    check(
        &[
            (
                &format!(
                    "object T:\n  def f{chain}(a: T0, k: T39) = \"chain\"\n  def f(a: Any, k: Any) = \"any\"\n  val r = f(1, 2)\n"
                ),
                error,
            ),
            (
                &format!(
                    "import scala.language.implicitConversions\nclass Foo:\n  def apply{chain}(a: T0, k: T39) = \"chain\"\n\
                     class Bar:\n  def apply(a: Int, k: Int) = \"bar\"\nimplicit def toBar(f: Foo): Bar = new Bar\n\
                     object T:\n  val foo = new Foo\n  val r = foo(1, 2)\n"
                ),
                error,
            ),
        ],
        &[
            "object T:\n  def f[A <: Int, B >: A, C >: B](a: A, k: C) = \"chain\"\n  def f(a: Any, k: Any) = \"any\"\n  val r = f(1, 2)\n",
            &accepted,
        ],
    );
}

#[test]
fn overloads_taking_an_argument_by_one_of_two_same_conversions() {
    let d = "import scala.language.implicitConversions\nclass D\nobject D:\n  \
             val x: Conversion[Int, D] = _ => D()\n  given a: x.type = x\n  given b: x.type = x\n";
    let rich = |m: &str, call: &str| {
        format!(
            "{d}class A:\n  def {m}(d: D): String = \"d\"\n  def {m}(s: String): String = \"s\"\n\
             class Rich:\n  def {m}(n: Int): String = \"rich\"\nimplicit def toRich(a: A): Rich = new Rich\n\
             object T:\n  val q = new A\n  val r = {call}\n"
        )
    };
    check(&[], &[&rich("apply", "q(1)"), &rich("m", "q.m(1)")]);
}

#[test]
fn double_definitions_are_e120_and_e161_errors() {
    let hint = "\n\nConsider adding a @targetName annotation to one of the conflicting definitions\nfor disambiguation.";
    check(
        &[
            (
                "trait A\ntrait B\nclass O:\n  def m(ab: A & B) = ab\n  def m(ab: B & A) = ab\n",
                &format!(
                    "Conflicting definitions:\ndef m(ab: A & B): A & B in class O at line 4 and\n\
                     def m(ab: B & A): B & A in class O at line 5\nhave the same type (ab: A): A after erasure.{hint}"
                ),
            ),
            (
                "object O:\n  def f(x: Int): Int = 1\n  def f(x: Int): String = \"\"\n",
                "Conflicting definitions:\ndef f(x: Int): Int in object O at line 2 and\n\
                 def f(x: Int): String in object O at line 3\nhave matching parameter types.",
            ),
            (
                "class Meters(val value: Double) extends AnyVal\nobject Lib:\n  def total(ms: Array[Meters]): Double = 0\n  def total(ds: Array[Double]): Double = 1\n",
                &format!(
                    "Conflicting definitions:\ndef total(ms: Array[Meters]): Double in object Lib at line 3 and\n\
                     def total(ds: Array[Double]): Double in object Lib at line 4\nhave the same type (ds: Double[]): Double after erasure.{hint}"
                ),
            ),
            (
                "class Meters(val value: Double) extends AnyVal\nobject Lib:\n  def total(ds: Array[Double]): Double = 1\n  def total(ms: Array[Meters]): Double = 0\n",
                &format!(
                    "Conflicting definitions:\ndef total(ds: Array[Double]): Double in object Lib at line 3 and\n\
                     def total(ms: Array[Meters]): Double in object Lib at line 4\nhave the same type (ms: Meters[]): Double after erasure.{hint}"
                ),
            ),
            (
                "class U(val u: Unit) extends AnyVal\nobject L:\n  def f(a: Array[Unit]): Int = 1\n  def f(a: Array[U]): Int = 0\n",
                &format!(
                    "Conflicting definitions:\ndef f(a: Array[Unit]): Int in object L at line 3 and\n\
                     def f(a: Array[U]): Int in object L at line 4\nhave the same type (a: U[]): Int after erasure.{hint}"
                ),
            ),
            (
                "object O:\n  def f(x: Array[List[Int]]): Int = 1\n  def f(x: Array[List[String]]): Int = 2\n",
                &format!(
                    "Conflicting definitions:\ndef f(x: Array[List[Int]]): Int in object O at line 2 and\n\
                     def f(x: Array[List[String]]): Int in object O at line 3\nhave the same type (x: List[]): Int after erasure.{hint}"
                ),
            ),
            ("object A:\n  {\n    val a: Int = 1\n    object a\n  }\n", "a is already defined as value a"),
            ("class G[B]:\n  class B\n", "B is already defined as type B"),
        ],
        &[],
    );
}

/// A local class of an inline method whose members clash once its type parameter is bound is
/// reported at the outermost call (E120), also when a nested inline call defines it, as dotty
/// reports it; it runs where they do not clash (#1076).
#[test]
fn local_classes_of_inline_expansions_clashing_after_erasure_are_e120_errors() {
    let lib = "inline def plain[V](v: V): String =\n  \
               class Box { def f(a: V): String = \"V\"; def f(a: (Int, String)): String = \"T\" }\n  \
               new Box().f(v) + new Box().f((1, \"y\"))\n";
    let direct = format!("{lib}object T:\n  val a = plain((1, \"x\"))\n");
    let nested = format!(
        "{lib}inline def outer[W](w: W): String = plain[W](w)\nobject T:\n  val a = outer((1, \"x\"))\n"
    );
    check_codes(&[(&direct, &[(120, "((1, \"x")]), (&nested, &[(120, "((1, \"x")])]);
    check(&[], &[&format!("{lib}object T:\n  val a = plain(2)\n")]);
}

/// A member of an anonymous class of an inline method that, once its type parameter is bound,
/// overrides a final member or one without `override` is E164 at the call, as dotty reports it;
/// one that overrides with `override` beside one that overrides nothing is accepted (#1331). Both
/// anonymous classes are E197 warnings.
#[test]
fn local_classes_of_inline_expansions_overriding_wrongly_are_e164_errors() {
    let program = "abstract class Fin { final def f(x: Int): String = \"Fin\" }
trait Foo { def f(x: Int): String = \"Foo\" }
inline def fin[V](v: V): String =
  val o: Fin = new Fin { def f(x: V): String = \"V\" }
  o.f(1)
inline def over[V](v: V): String =
  val o: Foo = new Foo { def f(x: V): String = \"V\" }
  o.f(1)
object T:
  val a = fin(2)
  val b = over(3)
";
    check_codes(&[(program, &[(197, "new Fin"), (197, "new Foo"), (164, "(2)"), (164, "(3)")])]);
    let correct = "trait Foo { def f(x: Int): String = \"Foo\" }
inline def over[V](v: V): String =
  val o: Foo = new Foo { override def f(x: Int): String = \"I\"; def f(x: V, y: Int): String = \"V\" }
  o.f(1)
object T:
  val a = over(2)
  val b = over(\"s\")
";
    check(&[], &[correct]);
}

/// The code of `typeChecks` whose inline expansion defines a class overriding a final member
/// (E164) or with members clashing after erasure (E120) does not type-check, the errors staying
/// inside it, as in dotty (#1331).
#[test]
fn expansion_checks_in_type_checks_code_stay_inside_it() {
    let program = "import scala.compiletime.testing.typeChecks
abstract class Fin { final def f(x: Int): String = \"Fin\" }
inline def fin[V](v: V): String =
  val o: Fin = new Fin { def f(x: V): String = \"V\" }
  o.f(1)
inline def clash[V](v: V): String =
  class Box { def g(a: V): String = \"V\"; def g(a: Int): String = \"I\" }
  new Box().g(1)
object T:
  val a: false = typeChecks(\"fin(2)\")
  val b: false = typeChecks(\"clash(2)\")
  val c: true = typeChecks(\"fin(\\\"s\\\") + clash(\\\"s\\\")\")
";
    check(&[], &[program]);
}

#[test]
fn wildcards_in_opaque_types_being_defined_are_not_wildcard_errors() {
    if universe().is_none() {
        return;
    }
    let got = outcome("object O:\n  opaque type L[X] = List[L[?]]\n");
    assert!(got.as_ref().is_err_and(|e| !e.contains("no wildcard")), "{got:?}");
}

#[test]
fn overloads_applied_to_type_arguments_are_chosen_by_untupled_arguments() {
    check(
        &[(
            "object M:
  def f[T](x: (Int, Int)): Int = x._1 + x._2
  def f[T](x: String): Int = x.length
def use = M.f[Int](1, 2)\n",
            "None of the overloaded alternatives match the arguments",
        )],
        &["object M:
  def create[T](using n: Int)(m: String, a: Int): Int =
    create[T](m, a, List(m))
  def create[T](using n: Int)(m: String, a: Int, ps: List[String]): Int =
    m.length + a + ps.size + n
def use(using Int) = M.create[String](\"ab\", 1)\n"],
    );
}

#[test]
fn type_members_of_a_class_and_its_self_type_merge_unless_ambiguous() {
    let same = "trait OS { type Q <: AnyRef }\ntrait MH { self: OS =>\n  type Q <: AnyRef\n  val q: Q\n}\n";
    let alias =
        "trait OS { type S = String }\ntrait MH { self: OS =>\n  type S <: AnyRef\n  def s(x: S): S = x\n}\n";
    let extension = "class Foo:\n  extension(x: String) def run: Unit = ???\n
object Bar extends Foo:\n  def run(v: Int): Unit = ???\n  \"ABC\".run\n";
    check(&[(alias, "unsupported ambiguous reference: inherited and defined outside")], &[same, extension]);
}

#[test]
fn anonymous_classes_refining_type_members_their_parents_declare_apart_are_typed() {
    let joint = "trait A1 { type U <: String }\ntrait B1 { type U <: CharSequence }
object M:\n  def f: Unit =\n    val x = new A1 with B1 { type U = String }\n    ()\n";
    check(&[], &[joint]);
}

#[test]
fn an_underspecified_nested_search_is_not_healed_by_a_lower_candidate() {
    let defs = "trait T1[A] { def name: String }
object T1 extends LowT1 {
  implicit def hi[A, B](implicit b: B): T1[A] = new T1[A] { def name = \"hi\" }
}
trait LowT1 { implicit def lo[A]: T1[A] = new T1[A] { def name = \"lo\" } }
def g1[A](implicit s: T1[A]): String = s.name\n";
    let open = format!("{defs}def f = g1\n");
    let closed = format!("{defs}def f = g1[Int]\n");
    check(&[(&open, "No given instance of type T1[A]"), (&closed, "No given instance of type T1[Int]")], &[]);
}

#[test]
fn ambiguous_searches_nested_in_a_can_equal_search_are_not_resolved_by_order() {
    let nested = "import scala.language.strictEquality
class Show[A]
given s1: Show[Int] = Show()
given s2: Show[Int] = Show()
case class Box[A](a: A)
given [A](using Show[A]): CanEqual[Box[A], Box[A]] = CanEqual.derived
def f = Box(1) == Box(1)\n";
    check(&[(nested, "mbiguous")], &[]);
}

#[test]
fn inferred_types_with_a_cyclic_wildcard_param_alias_are_refused() {
    let defs = "trait Template[+T <: Template[T]]:
  type Clone <: T { type Clone = Template.this.Clone }
  val self: Clone
def eat[F <: Template[F]](food: F): F = food.self.self
val food: Template[?] = ???\n";
    let inferred = format!("{defs}def test = eat(food.self)\n");
    let declared = format!("{defs}def test: Any = eat(food.self)\n");
    check(&[(&inferred, "unsupported type with cyclic wildcard parameter aliases")], &[&declared]);
}

#[test]
fn overloads_with_an_argument_of_cyclic_wildcard_param_aliases_are_refused() {
    let defs = "class FCov[+T <: Comparable[T]](val t: T):
  def get: T = t
def cmp[C <: Comparable[C]](c: C): String = \"cmp\"
def cmp(c: Any): String = \"any\"
val fc: FCov[?] = FCov(\"x\")\n";
    let cyclic = format!("{defs}def test = cmp(fc.get)\n");
    let acyclic = format!("{defs}def test = cmp(fc.t: Any)\n");
    check(&[(&cyclic, "unsupported type with cyclic wildcard parameter aliases")], &[&acyclic]);
}

#[test]
fn summon_inline_no_implicit_supplies_is_an_e172_error() {
    let defs = "import scala.annotation.implicitNotFound\nimport scala.compiletime.summonInline\n\
                @implicitNotFound(\"Could not find Show for type ${T}\")\ntrait Show[T]\n\
                object Show:\n  given Show[String] = new Show[String] {}\n  \
                inline def derived[T]: Show[T] = summonInline[Show[T]]\n\
                case class Unknown(str: String)\n";
    let missing = format!("{defs}def test = Show.derived[Unknown]\n");
    let plain = "import scala.compiletime.summonInline\ntrait Show[T]\nobject O { def g = summonInline[Show[String]] }\n";
    let found = format!("{defs}def test = Show.derived[String]\n");
    check(
        &[
            (&missing, "Could not find Show for type Unknown"),
            (plain, "No given instance of type Show[String] was found"),
        ],
        &[&found],
    );
}

/// A derivation by `summonInline` of a type whose candidates fail, one of them an inline method
/// whose expansion mismatches.
const INLINE_CANDIDATE: &str = "import scala.annotation.implicitNotFound\nimport scala.compiletime.summonInline\n\
    @implicitNotFound(\"Could not find Sc for type ${T}\")\ntrait Sc[T]\ntrait Derived[T]\n\
    object Sc:\n  def mk[T]: Sc[T] = new Sc[T] {}\n  \
    implicit inline def va[T <: Enumeration#Value]: Sc[T] = mk[T]\n  \
    implicit def un[T](implicit d: Derived[Sc[T]]): Sc[T] = mk[T]\n  \
    inline def derived[T]: Sc[T] = summonInline[Sc[T]]\n\
    case class Unknown(s: String)\n";

#[test]
fn summon_inline_with_a_failing_inline_candidate_is_an_e172_error() {
    let missing = format!("{INLINE_CANDIDATE}def test = Sc.derived[Unknown]\n");
    let found =
        format!("{INLINE_CANDIDATE}given Derived[Sc[Unknown]] = null\ndef test = Sc.derived[Unknown]\n");
    check(&[(&missing, "Could not find Sc for type Unknown")], &[&found]);
}

#[test]
fn parent_types_naming_constructor_parameters() {
    let refers = "The type of a class parent cannot refer to constructor parameters";
    let rejected = [
        ("class Foo[A]\nclass Foo1(val x: Int) extends Foo[x.type]\n", refers),
        ("class A\ntrait Bar[X]\ntrait Foo(val a: A) extends Bar[a.type]\n", refers),
        (
            "class Foo[T <: Singleton](x: T)\nclass Outer\nclass Evil(val outer: Outer) extends Foo(outer)\n",
            refers,
        ),
        ("enum Foo3[T](x: T) {\n  case Bar[S, T](y: T) extends Foo3[y.type](y)\n}\n", refers),
    ];
    let accepted = [
        "class Foo[A](a: A)\nclass Foo1(val x: Int) extends Foo[Int](x)\n",
        "class Foo[T](x: T)\nclass Outer\nclass Evil(val outer: Outer) extends Foo[Outer](outer)\n",
    ];
    check(&rejected, &accepted);
}

#[test]
fn forward_references_from_self_constructor_calls() {
    let forward = "forward reference not allowed from self constructor invocation";
    let rejected = [
        ("class A(a: Any) {\n  def this() = {\n    this(b)\n    def b = new {}\n  }\n}\n", forward),
        (
            "class A(a: Int, b: Int = 0, c: Int = 1) {\n  def this(s: String) =\n    this(c = later, a = 1)\n    def later = s.length\n}\n",
            forward,
        ),
    ];
    let accepted = ["class A(a: Any) {\n  def this() = {\n    this(A.b)\n  }\n}\nobject A { def b = 1 }\n"];
    check(&rejected, &accepted);
}

#[test]
fn conflicting_parents() {
    let conflicting = "inherits conflicting instances of";
    let rejected = [
        (
            "trait A[+X]\ncase class B[+X](val x: X) extends A[X]\nclass C[+X](x: Any) extends B[Any](x) with A[X]\n",
            conflicting,
        ),
        (
            "class A[+X](val x: X)\nclass B[+X](val y: X) extends A[X](y)\ntrait T[+X] extends A[X]\nclass C extends B(5) with T[String]\n",
            conflicting,
        ),
        (
            "trait A\ntrait B extends A\ntrait M[+T]\ncase class MA(id: Int) extends M[A]\nclass MB(id: Int) extends MA(id) with M[B]\n",
            conflicting,
        ),
        (
            "class A { def foo: Int = 1 }\ntrait B extends A\nabstract class D { def foo: Int }\nclass C extends D with B\n",
            "illegal trait inheritance: superclass D does not derive from trait B's superclass A",
        ),
        (
            "trait Foo\nclass Bar\ntrait CTrait[+A](val a: A)\ntrait DTrait[+B] extends CTrait[B]\nfinal class F1 extends DTrait[Foo] with CTrait[Bar](new Bar)\n",
            "illegal parameter initialization of value a",
        ),
    ];
    let accepted = [
        "trait A[+X]\ncase class B[+X](val x: X) extends A[X]\nclass C[+X](x: X) extends B[X](x) with A[X]\n",
        "class A { def foo: Int = 1 }\ntrait B extends A\nclass D extends A\nclass C extends D with B\n",
        "trait Foo { def name: String }\nclass Bar\ntrait CTrait[+A](val a: A)\ntrait DTrait[+B] extends CTrait[B]\n\
         final class F5 extends DTrait[Foo] with CTrait[Foo & Bar](new Bar with Foo { def name = \"hello\" })\n",
        "trait Ok extends Any with java.io.Serializable\n",
        "trait Ord[A] extends Any with java.lang.Comparable[A]\n",
        "trait Rep(val xs: Int*)\nclass C extends Rep(1, 2, 3)\n",
    ];
    check(&rejected, &accepted);
}

#[test]
fn illegal_paths_and_sam_types() {
    let paths = "class C { type T }\nclass Test {\n  type D <: C\n  lazy val a: C = ???\n  final lazy val b: C = ???\n  \
                 val c: D = ???\n  final lazy val d: D = ???\n";
    let lazy_path =
        "class A:\n  lazy val a: B = new B\n  final lazy val b: B = new B\nclass B:\n  val x = 1\n";
    let rejected = [
        (format!("{paths}  val x1: a.T = ???\n}}\n"), "refers to nonfinal lazy value a"),
        (format!("{paths}  val x4: d.T = ???\n}}\n"), "is not a concrete type"),
        (
            "class Hello {\n  class Foo {\n    class Bar\n    final lazy val s: Bar = ???\n  }\n  lazy val foo: Foo = ???\n  \
             val x: foo.s.type = ???\n}\n"
                .to_owned(),
            "refers to nonfinal lazy value foo",
        ),
        ("trait Foo[E <: Enumeration] {\n  type StV = E#Value\n}\n".to_owned(), "E is not a legal path"),
        (
            "trait SAM {\n  type T >: Int\n  def apply(x: Int): Int\n}\nobject O {\n  \
             val fn: SAM { type T = String } = (i: Int) => i\n}\n"
                .to_owned(),
            "is not a legal SAM type",
        ),
        ("val hello: String = \"hello\"\nval s: String = new hello.type()\n".to_owned(), "is not a class type"),
        (format!("{lazy_path}object T:\n  def f(o: A) =\n    import o.a.x\n    x\n"), "refers to nonfinal lazy value a"),
        (format!("{lazy_path}class C(o: A):\n  export o.a.x\n"), "refers to nonfinal lazy value a"),
    ];
    let accepted = [
        format!("{paths}  val x2: b.T = ???\n  val x3: c.T = ???\n}}\n"),
        format!("{lazy_path}object T:\n  def f(o: A) =\n    import o.b.x\n    x\n"),
        "trait SAM {\n  type T >: Int\n  def apply(x: Int): Int\n}\nobject O {\n  val fn: SAM { type T = Any } = (i: Int) => i\n}\n"
            .to_owned(),
        "object E extends Enumeration { val A = Value }\ntrait Foo { type StV = E.Value }\n".to_owned(),
        "class Box { type TT = Int }\nobject Ob extends Box\nclass UseLazy {\n  lazy val m: Ob.type = Ob\n  val x: m.TT = 1\n}\n"
            .to_owned(),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    let accepted: Vec<&str> = accepted.iter().map(String::as_str).collect();
    check(&rejected, &accepted);
}

#[test]
fn paths_through_joint_members_with_conflicting_bounds() {
    let future = "//> using options -source future\n";
    let parts =
        "trait LowerBound[T] { type M >: T }\ntrait UpperBound[U] { type M <: U }\nclass Box[V](val v: V)\n";
    let direct = |lo: &str| {
        format!(
            "{parts}object O {{\n  final lazy val v: UpperBound[String] & LowerBound[{lo}] = ???\n  def f(t: v.M): v.M = t\n}}\n"
        )
    };
    let boxed = |lo: &str| {
        format!(
            "{parts}object O {{\n  lazy val box: Box[UpperBound[String] & LowerBound[{lo}]] = new Box(???)\n  \
                 def f(t: box.v.M): box.v.M = t\n}}\n"
        )
    };
    let aliased = |lo: &str| {
        format!(
            "{parts}type X[A] = UpperBound[String] {{ type M >: A }}\nobject O {{\n  \
                 final lazy val v: X[{lo}] = ???\n  def f(t: v.M): v.M = t\n}}\n"
        )
    };
    let caster = "trait Sub {\n  type M\n  type L <: M\n  type U >: M\n  type M2 >: L <: U\n}\nclass Box[V](val v: V)\n\
                  class Caster[LL, UU] {\n  trait S2 {\n    type L = LL\n    type U = UU\n  }\n  \
                  final lazy val box: Box[S2 & Sub] = new Box(???)\n  def f(t: box.v.M2): box.v.M2 = t\n}\n";
    let conflict = "with possibly conflicting bounds";
    let rejected = [
        (direct("Int"), conflict),
        (aliased("Int"), conflict),
        (format!("{future}{}", boxed("Int")), conflict),
        (format!("{future}{caster}"), "has a member L with possibly conflicting bounds"),
    ];
    let accepted = [
        direct("Null"),
        aliased("Null"),
        format!("{future}{}", boxed("Null")),
        boxed("Int"),
        caster.to_owned(),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    let accepted: Vec<&str> = accepted.iter().map(String::as_str).collect();
    check(&rejected, &accepted);
}

#[test]
fn paths_through_conflicting_base_types_and_projections() {
    let path = |ty: &str| {
        format!(
            "trait Cell[T] {{ type K; def get: T }}\ntrait Co[+T] {{ type K }}\nobject O {{\n  \
             final lazy val v: {ty} = ???\n  def f(t: v.K): v.K = t\n}}\n"
        )
    };
    let rejected = [
        (path("Cell[Int] & Cell[String]"), "has conflicting base types Cell[Int] and Cell[String]"),
        (path("Cell[? >: Int <: String]"), "with possibly conflicting parameter bounds Int <: ... <: String"),
        (
            "trait U { type M <: String }\ntrait L { type M >: Int }\nobject O { val z: (U & L)#M = 1 }\n"
                .to_owned(),
            "U & L is not a legal path\nsince it has a member M with possibly conflicting bounds",
        ),
    ];
    let accepted = [
        path("Co[Int] & Co[String]"),
        path("Cell[? >: Null <: String]"),
        path("Cell[Int] & Cell[Int]"),
        "trait U { type M <: CharSequence }\ntrait L { type M >: String }\nobject O { val z: (U & L)#M = \"\" }\n"
            .to_owned(),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    let accepted: Vec<&str> = accepted.iter().map(String::as_str).collect();
    check(&rejected, &accepted);
}

#[test]
fn method_signatures_naming_types_their_prefix_lacks() {
    let selves = "trait Y { self: Z =>\n  type B = A\n  def f(a: B): Unit = ()\n  def g(): A = ???\n}\n\
                  trait Z {\n  type A\n}\n";
    let lift = "trait T { self: { type M = Int } =>\n  type T = self.M\n  def lift(x: Int): T = x\n}\n";
    let rejected = [
        (
            format!("trait X {{ self: Y =>\n  f(g())\n}}\n{selves}"),
            "Cannot resolve reference to type (X.this : Y & X).A",
        ),
        (
            format!("{lift}class Test {{\n  val t = new T {{ type M = Int }}\n  t.lift(1)\n}}\n"),
            "M exists as a member of the self type",
        ),
        (
            "trait M { type Map; type Key }\nobject Foo {\n  val c: ((m: M) => m.Map => Int) => Int =\n    \
             s => s(???)(???)\n}\n"
                .to_owned(),
            "Cannot resolve reference to type (?1 : Nothing).Map",
        ),
    ];
    let accepted = [
        format!("trait X {{ self: Y & Z =>\n  f(g())\n}}\n{selves}"),
        format!(
            "{lift}class Test {{\n  val t: T {{ type M = Int }} = new T {{ type M = Int }}\n  t.lift(1)\n}}\n"
        ),
        "trait M { type Map; type Key }\nobject Foo {\n  val c: ((m: M) => m.Map => Int) => Int =\n    \
         s => s(new M { type Map = Int; type Key = Int })(1)\n}\n"
            .to_owned(),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    let accepted: Vec<&str> = accepted.iter().map(String::as_str).collect();
    check(&rejected, &accepted);
}

#[test]
fn inaccessible_classes_created_by_inlined_code() {
    let test = "object Test {\n  private class A() { def test = 42 }\n  private type T = Int\n  \
                inline def foo: Int = A().test\n  inline def bar: Int = { val a: A = null; println(a); 1 }\n  \
                inline def baz: Int = { val t: T = 1; t }\n  def here = foo\n  \
                private class G[X](val x: X)\n  inline def gen: Int = G[Int](1).x + new G(2).x\n}\n";
    check(
        &[(
            format!("{test}@main def main = Test.foo\n").as_str(),
            "class A cannot be accessed as a member of Test.type from the top-level definitions in package \
             <empty>",
        )],
        &[
            format!("{test}@main def main = Test.bar + Test.baz + Test.here + Test.gen\n").as_str(),
            "package lib:\n  trait RV:\n    private[lib] abstract class R[T](val x: T):\n      def get: T\n    \
             inline def mk[T](v: T): R[T] = new R[T](v) { def get = x }\n    \
             private[lib] class S[T](val x: T)\n    inline def ms[T](v: T): T = new S[T](v).x\n  \
             object Api extends RV\n@main def run = println(lib.Api.mk(\"a\").get + lib.Api.ms(\"b\"))\n",
        ],
    );
}

#[test]
fn bean_accessors_are_invisible_to_scala_code() {
    let a = "class A:\n  @scala.beans.BeanProperty val x = 6\n";
    check(
        &[
            (
                format!("{a}class B(val a: A):\n  def x = a.getX()\n").as_str(),
                "value getX is not a member of A",
            ),
            ("class A:\n  @scala.beans.BeanProperty val x = 6\n  def y = getX()\n", "Not found: getX"),
        ],
        &[format!("{a}class B(val a: A):\n  def x = a.x\n").as_str()],
    );
}

#[test]
fn misplaced_static_public_in_binary_and_unroll_annotations() {
    let unroll = "//> using options -experimental\nimport scala.annotation.unroll\n";
    let pib = "import scala.annotation.publicInBinary\n";
    check(
        &[
            (
                "import annotation.static\nabstract class A { def x: Int }\nclass T\nobject T extends A {\n  \
                 @static override val x = 10\n}\n",
                "@static members cannot override or implement non-static ones",
            ),
            (
                format!("{unroll}trait U(a: String, @unroll b: Boolean = true)\n").as_str(),
                "implementation restriction: Cannot unroll parameters of a trait constructor",
            ),
            (
                format!(
                    "{unroll}case class C(s: String, y: Boolean = true)\nobject C {{\n  \
                     def apply(s: String, @unroll y: Boolean = true): C = new C(s, y)\n}}\n"
                )
                .as_str(),
                "Cannot unroll parameters of method apply of a case class companion object",
            ),
            (format!("{pib}@publicInBinary class C\n").as_str(), "@publicInBinary cannot be used on class definitions"),
            (
                format!("{pib}class C:\n  def f =\n    @publicInBinary def g = ()\n    g\n").as_str(),
                "@publicInBinary cannot be used on local definitions",
            ),
            (
                format!("{pib}class Bar(@publicInBinary x: Int)\n").as_str(),
                "@publicInBinary cannot be non `val` constructor parameters",
            ),
        ],
        &[
            "import annotation.static\nclass T\nobject T {\n  @static val x = 10\n}\n",
            format!("{unroll}final class F(a: String, @unroll b: Boolean = true)\n").as_str(),
            format!("{pib}class Bar(@publicInBinary private[Bar] val z: Int):\n  @publicInBinary private[Bar] def h = z\n")
                .as_str(),
            format!("package p\n{pib}@publicInBinary private[p] object O\n").as_str(),
        ],
    );
}

/// Misplaced `@static`, `@publicInBinary` and `@unroll` are reported at the line of the name of
/// their definition, not of the annotation.
#[test]
fn misplaced_annotations_are_reported_at_their_definition() {
    let cases = [
        (
            "import annotation.static\nabstract class A { def x: Int }\nclass T\nobject T extends A {\n  \
             @static\n  override val x = 10\n}\n",
            (6, 132),
        ),
        ("import scala.annotation.publicInBinary\n@publicInBinary\nclass C\n", (3, 0)),
        (
            "//> using options -experimental\nimport scala.annotation.unroll\ntrait U(a: String,\n  @unroll\n  \
             b: Boolean = true)\n",
            (5, 207),
        ),
    ];
    for (text, error) in cases {
        let Some(errors) = error_lines(text) else { return };
        assert_eq!(errors, [error], "{text}");
    }
}

/// The lines and codes of the errors of typing `text` alone, those dotty reports in erasure
/// included; none without the library.
fn error_lines(text: &str) -> Option<Vec<(usize, u16)>> {
    let diags = match typed_unit(text, Units::errors_first())? {
        Ok(typed) => typed.diags,
        Err(Fallback::Errors(d)) => d,
        Err(Fallback::Unsupported { what, .. }) => panic!("unsupported {what} in {text}"),
    };
    let errors = diags.items.iter().filter(|d| d.level == syntax::diag::Level::Error);
    let line = |d: &syntax::diag::Diagnostic| text[..d.start as usize].matches('\n').count() + 1;
    Some(errors.map(|d| (line(d), d.id.map_or(0, |id| id.code.number()))).collect())
}

/// Cases whose type test no value of the selector's type can pass are E030 errors, at the line
/// of the case; tests of traits, unions and primitives a reference may box pass, as do tests in
/// inline methods.
#[test]
fn type_tests_of_unrelated_classes_are_unreachable_case_errors() {
    let rejected = [
        "object T:\n  None match\n    case Some(0) => 1\n",
        "def f(x: Option[Int]) = x match\n  case Some(_: Double) => 1\n  case None => 2\n",
        "class A\nclass B\ndef f(x: A) = x match\n  case x: B => 1\n  case _ => 2\n",
        "case class A(a: Int)\ncase class B(b: Int)\ncase class C(c: Int)\ndef f(x: A | B) = x match\n  \
         case A(_) => 1\n  case C(_) => 2\n",
        "def f = (1, 2) match\n  case (1, x, 3) => x\n",
        "def f = (0: Short) match\n  case x: Int => 1\n  case _ => 2\n",
        "def f = try ??? catch\n  case e: Int => 1\n",
        "def f(x: 1 | 2) = x match\n  case _: Long => 1\n  case _ => 2\n",
    ];
    for text in rejected {
        let Some(errors) = error_lines(text) else { return };
        let last = text.trim_end().lines().count();
        let case = if text.contains("case _") || text.contains("case None") { last - 1 } else { last };
        assert_eq!(errors, [(case, 30)], "{text}");
    }
    let accepted = [
        "trait T\nclass K\ndef f(x: T) = x match\n  case _: K => 1\n  case _ => 0\n",
        "def f(x: Any) = x match\n  case _: Int => 1\n  case _ => 0\n",
        "def f(x: Int) = x match\n  case _: String => 1\n  case _ => 0\n",
        "trait T\nclass K\nfinal class F\ndef f(x: K) = x match\n  case _: (F | T) => 1\n  case _ => 0\n",
        "def f(x: java.lang.Integer) = x match\n  case _: Int => 1\n  case _ => 0\n",
        "final class F\ndef f(x: Null) = x match\n  case _: F => 1\n  case _ => 0\n",
        "class K\ndef f(x: K) = x match\n  case _: java.io.Serializable => 1\n  case _ => 0\n",
        "class K\nclass L\ninline def f(x: K) = x match\n  case _: L => 1\n  case _ => 0\n\
         inline def h = None match\n  case Some(0) => 1\n  case _ => 0\ndef g = f(new K) + h\n",
        "def f(x: Int *: Int *: Int *: EmptyTuple) = x match\n  case (a, b) => 1\n  case _ => 2\n",
    ];
    for text in accepted {
        assert_eq!(error_lines(text), Some(Vec::new()), "{text}");
    }
}

/// A tuple pattern of more than 22 elements on a tuple of another arity is no unreachable-case
/// error: the selector's class is that of its erasure, `TupleXXL`, as the pattern's (#790).
#[test]
fn type_tests_of_large_tuples_of_another_arity_are_sensical() {
    let tuple = |n: usize, elem: &str| vec![elem; n].join(", ");
    for (selected, matched) in [(23, 24), (24, 23)] {
        let text =
            format!("def f = ({}) match\n  case ({}) => 1\n", tuple(selected, "1"), tuple(matched, "_"));
        assert_eq!(error_lines(&text), Some(Vec::new()), "{selected} against {matched}");
    }
}

#[test]
fn array_element_operations_on_an_array_self_type() {
    let expected = "Expected Array but was Foo";
    check_errors(
        &[
            ("class Foo[U] { self: Array[U] =>\n  self(0)\n}\n", expected),
            ("class Foo[U] { self: Array[U] =>\n  def a = self.apply(0)\n}\n", expected),
            ("class Foo[U] { self: Array[U] =>\n  def b(u: U) = this(0) = u\n}\n", expected),
        ],
        &[
            "class Foo[U] { self: Array[U] =>\n  def c = self.length\n}\nclass Bar { def d(xs: Array[Int]) = xs(0) }\n",
        ],
    );
}

/// Checks that each of `rejected` has exactly its error, also one erasure reports, and that
/// `accepted` has none.
fn check_errors(rejected: &[(&str, &str)], accepted: &[&str]) {
    let errors = |text: &str| {
        let diags = match typed_unit(text, Units::errors_first())? {
            Ok(typed) => typed.diags,
            Err(Fallback::Errors(d)) => d,
            Err(Fallback::Unsupported { what, .. }) => panic!("unsupported {what} in {text}"),
        };
        let errors = diags.items.iter().filter(|d| d.level == syntax::diag::Level::Error);
        Some(errors.map(|d| d.message.clone()).collect::<Vec<_>>())
    };
    for &(text, error) in rejected {
        let Some(got) = errors(text) else { return };
        assert_eq!(got, [error], "{text}");
    }
    for text in accepted {
        assert_eq!(errors(text), Some(Vec::new()), "{text}");
    }
}

#[test]
fn type_tests_of_singleton_null_or_nothing() {
    let singleton = "trait Singleton cannot be used in runtime type tests";
    let rejected = [
        ("def f(x: Any) = x match\n  case s: Singleton => 1\n  case _ => 2\n", singleton),
        ("def f(x: \"a\") = x match\n  case s: (String & Singleton) => 1\n", singleton),
        (
            "type Axis = String & Singleton\ndef f(s: (Axis, Int) | Tuple1[(Axis, Int)]) = s match\n  \
                 case (dim: Axis, size: Int) => dim\n  case _ => \"\"\n",
            singleton,
        ),
        (
            "def f(x: Any) = x match\n  case s: Nothing => 1\n  case _ => 2\n",
            "class Nothing cannot be used in runtime type tests",
        ),
        (
            "def f(x: Matchable) = x match\n  case _: (Singleton { def foo: Int }) => 1\n  case _ => 2\n",
            singleton,
        ),
    ];
    let calls = [
        ("def k(x: Any) = x.isInstanceOf[Singleton]\n", singleton),
        ("def k = null.isInstanceOf[Null]\n", "class Null cannot be used in runtime type tests"),
    ];
    let inline = "inline def g(x: Any) = x match\n  case s: Singleton => 1\n  case _ => 2\n\
                  inline def h(x: Any) = x.isInstanceOf[Singleton]\n";
    check_errors(&rejected, &[inline]);
    check_errors(&calls, &[]);
}

/// The unreachable-case error of a typed pattern that binds in parentheses, as a bind `k @` or
/// as a variable `m: B`, is at the outermost bind.
#[test]
fn unreachable_case_errors_are_at_the_outermost_bind() {
    for pattern in ["k @ (b @ (_: B))", "k @ (b @ (m: B))", "k @ (m: B)"] {
        let text = format!("class A\nclass B\ndef f(x: A) = x match\n  case {pattern} => 1\n  case _ => 2\n");
        let Some(typed) = typed_unit(&text, Units::errors_first()) else { return };
        let diags = match typed {
            Ok(typed) => typed.diags,
            Err(Fallback::Errors(d)) => d,
            Err(Fallback::Unsupported { what, .. }) => panic!("unsupported {what} in {text}"),
        };
        let errors = diags.items.iter().filter(|d| d.level == syntax::diag::Level::Error);
        let starts: Vec<u32> = errors.map(|d| d.start).collect();
        assert_eq!(starts, [text.find("k @").unwrap() as u32], "{text}");
    }
}

#[test]
fn poly_function_uses_and_context_function_parents() {
    let reserved = "`PolyFunction` marker trait is reserved for compiler generated refinements";
    let must_refine = "PolyFunction subtypes must refine the apply method";
    let rejected = [
        ("val p: PolyFunction = [A] => (xs: List[A]) => xs.headOption\n", must_refine),
        ("def f(a: Option[PolyFunction]) = ()\n", must_refine),
        ("def f: PolyFunction {} = ???\n", must_refine),
        (
            "def f: PolyFunction { def foo(x: Int): Int } = ???\n",
            "PolyFunction only supports apply method refinements",
        ),
        (
            "def f: PolyFunction { def apply: Int } = ???\n",
            "Implementation restriction: PolyFunction apply must have",
        ),
        ("val f = new PolyFunction { def apply(x: Int): Int = x }\n", reserved),
        ("trait P extends PolyFunction\nclass C extends P\n", reserved),
        ("trait F extends (Int ?=> Unit)\n", "trait F cannot extend a context function class"),
    ];
    let accepted = [
        "val p: [A] => List[A] => Option[A] = [A] => (xs: List[A]) => xs.headOption\n",
        "def f: PolyFunction { def apply[A](x: A): A } = [A] => (x: A) => x\n",
        "val f: Int ?=> Int = summon[Int]\n",
        "trait F extends (Int => Unit)\n",
    ];
    check(&rejected, &accepted);
}

#[test]
fn context_function_parent_error_at_the_class_name() {
    let Some(typed) = typed("object O:\n  trait F extends (Int ?=> Unit)\n") else { return };
    let Err(Fallback::Errors(d)) = typed else { panic!("no type errors") };
    let spans: Vec<_> = d.unique().iter().map(|d| (d.start, d.end)).collect();
    assert_eq!(spans, [(18, 18)]);
}

#[test]
fn redefined_core_classes_of_package_scala_are_e149_errors() {
    check(
        &[
            ("package scala\nobject Null\n", "illegal redefinition of standard object Null"),
            ("package scala\nsealed trait Null\n", "illegal redefinition of standard class Null"),
        ],
        &["package p\nobject Null\nclass Any\n", "package scala\ndef Nothing = 1\n"],
    );
}

#[test]
fn packages_named_like_a_type_of_their_owner_are_e033_errors() {
    check(
        &[(
            "package foo {\n  trait id\n}\npackage foo {\n  package id {\n    class Bar\n  }\n}\n",
            "Trying to define package with same name as trait id",
        )],
        &[
            "package foo {\n  trait id\n}\npackage foo {\n  package id2 {\n    class Bar\n  }\n}\n",
            "class id\npackage id {\n  class Z\n}\n",
        ],
    );
}

#[test]
fn member_classes_of_a_class_and_its_companion_with_one_name_are_e096_errors() {
    check(
        &[
            (
                "object Test {\n  object Foo\n}\nclass Test {\n  class Foo\n}\n",
                "Name clash: both class Test and",
            ),
            (
                "object Test {\n  class Foo\n}\nclass Test {\n  object Foo\n}\n",
                "its companion object defines Foo",
            ),
        ],
        &["object Test {\n  object Foo\n}\nclass Test {\n  class Bar\n}\n"],
    );
}

#[test]
fn main_methods_not_accessible_statically_are_errors() {
    let text = "method go cannot be a main method since it cannot be accessed statically";
    check(
        &[
            ("class C { @main def go(): Unit = () }\n", text),
            ("class C { object O { @main def go(): Unit = () } }\n", text),
        ],
        &["object O { object P { @main def go(): Unit = () } }\n"],
    );
}

#[test]
fn main_proxies_named_like_an_object_without_companion_class_are_errors() {
    check(
        &[(
            "object foo {\n  @main def foo(x: Int) = ()\n}\n",
            "foo and foo produce classes that overwrite one another",
        )],
        &["object bar {\n  @main def foo(x: Int) = ()\n}\n"],
    );
}

/// Two member classes of one binary name, a top-level `P$X` and a class `X` of `P`, are one error
/// at the last entered (#1319); a local class is none.
#[test]
fn classes_of_one_binary_name_are_one_error() {
    let text = "a.P$X and a.P$X produce classes that overwrite one another";
    check(
        &[
            ("package a\nclass P$X\nobject P { class X }\n", text),
            ("package a\nobject P { class X }\nclass P$X\n", text),
            ("package a\nclass P { class X }\nclass P$X\n", text),
            ("package a\nobject P { object X }\nobject P$X\n", "a.P$X$ and a.P$X$ produce"),
            ("package a\nobject P { object Q { class X } }\ntrait P$Q$X\n", "a.P$Q$X and a.P$Q$X"),
        ],
        &["package a\nclass P$Y\nobject P { class X }\n", "package a\nclass P$X\ndef f = { class P; 1 }\n"],
    );
    check_codes(&[("package a\nclass P$X\nobject P { class X }\n", &[(230, "P$X"), (0, "X }")])]);
}

/// Two nested classes whose binary names are equal and longer than `compactify` keeps are one
/// error (#1319).
#[test]
fn classes_of_one_long_binary_name_are_one_error() {
    let x = format!("X{}", "a".repeat(240));
    let code = format!("package a\nobject P {{ class Q {{ class {x} }} }}\nobject P$Q {{ class {x} }}\n");
    check_codes(&[(&code, &[(230, "P$Q {"), (0, &format!("{x} }}\n"))])]);
}

#[test]
fn uses_of_experimental_definitions_outside_experimental_scopes_are_errors() {
    let lib = "import scala.annotation.experimental\n@experimental def foo: Int = 1\n";
    let exp_class = "import scala.annotation.experimental\n@experimental case class A(i: Int)\n";
    let rejected = [
        (format!("{lib}def bar: Int = foo\n"), "method foo is marked @experimental"),
        (format!("{lib}class C:\n  def bar =\n    def g = foo\n    g\n"), "Experimental definition may only"),
        (format!("{exp_class}def f = A(1)\n"), "is marked @experimental"),
        (format!("{exp_class}def f(a: A) = 1\n"), "class A is marked @experimental"),
        (
            "import scala.annotation.experimental\n@experimental(\"soon\") class B\ndef f = new B\n"
                .to_owned(),
            "class B is marked @experimental: soon",
        ),
        (
            "def f =\n  import scala.language.experimental.namedTypeArguments\n  1\n".to_owned(),
            "Experimental feature local import may only be used under experimental mode",
        ),
    ];
    let accepted = [
        format!("{lib}@experimental def bar: Int = foo\n"),
        format!("{lib}@experimental class C:\n  def bar =\n    def g = foo\n    g\n"),
        format!("{lib}@experimental object O:\n  def bar = foo\n"),
        format!("{exp_class}@experimental def f(a: A) = A(1)\n"),
        format!("//> using options -experimental\n{lib}def bar: Int = foo\n"),
        "import language.experimental.captureChecking\nclass C:\n  final class W(p: Int => Boolean) uses C.this:\n    \
         def g = p(1)\n"
            .to_owned(),
        "def f =\n  import scala.language.experimental.macros\n  1\n".to_owned(),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(p, e)| (p.as_str(), *e)).collect();
    check(&rejected, &accepted.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn uses_of_preview_definitions_without_the_preview_option_are_errors() {
    let lib = "package scala\nimport scala.annotation.internal.preview\n@preview(\"soon\") def f1() = 1\n";
    let program = format!("{lib}def g() = f1()\n");
    check(&[(program.as_str(), "method f1 is marked @preview: soon")], &[]);
}

#[test]
fn experimental_language_imports_enable_only_the_statements_after_them() {
    let lib = "import scala.annotation.experimental\n@experimental object E:\n  val x = 1\n";
    let viral = "import scala.language.experimental.namedTypeArguments\n";
    let rejected = [
        format!("{lib}import E.x\n{viral}def f = x\n"),
        format!(
            "package a:\n  import scala.annotation.experimental\n  @experimental object E:\n    val x = 1\n\
             package b:\n  import a.E.x\n  def f = x\npackage c:\n  {viral}"
        ),
    ];
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|p| (p.as_str(), "object E is marked")).collect();
    let accepted = [
        format!("{lib}{viral}import E.x\nexport E.x as y\ndef f = x + y\n"),
        format!("{lib}export E.x as y\n{viral}"),
    ];
    check(&rejected, &accepted.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn uses_after_a_local_experimental_import_are_not_errors() {
    let program = "import scala.annotation.experimental\nclass Lib:\n  @experimental def e: Int = 1\ndef g =\n  \
                   import scala.language.experimental.namedTypeArguments\n  Lib().e\n";
    if universe().is_none() {
        return;
    }
    let errors = outcome(program).expect_err(program);
    assert!(errors.contains("feature local import") && !errors.contains("is marked"), "{errors}");
}

#[test]
fn main_proxies_of_experimental_main_methods_are_experimental() {
    check(&[], &["@main @scala.annotation.experimental def run(): Unit = println(1)\n"]);
}

#[test]
fn default_getters_of_an_overloaded_experimental_method_are_experimental() {
    let program = "import scala.annotation.experimental\n@experimental object Exp:\n  val one = 1\nclass C:\n  \
                   @experimental def f(x: Int = Exp.one): Int = x\n  def f(s: String): Int = 0\n";
    check(&[], &[program]);
}

#[test]
fn a_block_local_value_bounding_a_singleton_bounded_type_argument_is_avoided_into_an_e057_error() {
    let program = |class: &str| {
        format!(
            "class Inv[A <: Singleton](x: A)
object Inv {{ def empty[A <: Singleton]: Inv[A] = new Inv(???) }}
class Inv2[A](x: A)
object Inv2 {{ def empty[A]: Inv2[A] = new Inv2(???) }}
object Test {{
  def inv(cond: Boolean) =
    if (cond)
      val x: Int = 1
      new {class}(x)
    else
      {class}.empty
}}\n"
        )
    };
    let message = "Type argument Int does not conform to upper bound Singleton";
    check(&[(&program("Inv"), message)], &[&program("Inv2")]);
    let rejected = program("Inv");
    let Some(Err(Fallback::Errors(d))) = typed(&rejected) else { return };
    let line = |o: u32| rejected[..o as usize].matches('\n').count() + 1;
    let got: Vec<(usize, &str)> =
        d.unique().into_iter().map(|d| (line(d.offset.unwrap_or(0)), d.message.as_str())).collect();
    assert_eq!(got, [(9, message), (11, message)], "the local's case and `Inv.empty` unified with it");
}

/// The lines, codes and messages of the warnings of typing `text` alone; none without the library.
fn warnings(text: &str) -> Option<Vec<(usize, u16, String)>> {
    let Ok(typed) = typed_unit(text, Units::errors_first())? else { panic!("{text} not typed") };
    let line = |d: &syntax::diag::Diagnostic| text[..d.start as usize].matches('\n').count() + 1;
    let warnings = typed.diags.items.iter().filter(|d| d.level == syntax::diag::Level::Warning);
    Some(warnings.map(|d| (line(d), d.id.map_or(0, |id| id.code.number()), d.message.clone())).collect())
}

/// A match type whose selector matches none of its cases is an E184 warning once, at the term
/// definition where dotty first reduces it: the method whose body summons it, a parameter, a
/// lambda's parameter; not where a type alias held it first (#781).
#[test]
fn match_types_matching_no_case_are_warned_about_once() {
    let m = "type M[X] = X match\n  case Int => String\n";
    let text = |s: &str| {
        format!(
            "Match type reduction failed since selector {s}\nmatches none of the cases\n\n    case Int => String"
        )
    };
    let cases = [
        (
            m.to_owned()
                + "trait TC[A] { def name: String }\nobject M { given [X]: TC[M[X]] with { def name = \"M\" } }\n\
                 def f[X](x: X)(using tc: TC[M[X]]): String = tc.name\ndef test(): Unit =\n  println(f(true))\n",
            vec![(6, 184, text("Boolean"))],
        ),
        (
            format!(
                "{m}object O:\n  def g(x: M[Boolean]): M[Boolean] = x\n  val v: M[Boolean] = null.asInstanceOf[M[Boolean]]\n"
            ),
            vec![(4, 184, text("Boolean"))],
        ),
        (format!("{m}object O:\n  val f = (x: M[Short]) => x\n"), vec![(4, 184, text("Short"))]),
        (format!("{m}object O:\n  type T = M[Boolean]\n  def k(): T = null.asInstanceOf[T]\n"), vec![]),
    ];
    for (program, expected) in cases {
        let Some(got) = warnings(&program) else { return };
        assert_eq!(got, expected, "{program}");
    }
}

/// A literal case is an E030 warning after one of the same value and type, through `final val`,
/// `inline val`, aliases and singleton types, in alternatives, type patterns and arguments; not
/// after an equal literal of another type, `0.0` after `-0.0` or a case with a guard.
#[test]
fn literal_cases_are_unreachable_after_the_same_literal() {
    let objects = "object K:\n  final val X = 2\n  inline val I = 7\n  final val S = \"a\"\n  type Two = 2\n  \
                   val t: Two = 2\n  val y: 3 = 3\n  val z: y.type = y\n  final val N = -0.0\n";
    let cases: [(&str, &[&str], &[usize]); 8] = [
        ("Int", &["1 | 2", "K.X", "K.I", "7", "K.z", "3", "K.y"], &[1, 3, 5, 6]),
        ("Int", &["K.t", "2", "'a'", "97"], &[1]),
        ("Int", &["_: (1 | 2)", "2", "_: 3", "3 | 4", "4"], &[1, 4]),
        ("Double", &["0.0", "-0.0", "K.N", "1.0", "1"], &[2, 4]),
        ("Any", &["1", "1L", "1.0", "'\\u0001'", "1", "1L", "null", "null", "()", "()"], &[4, 5, 7, 9]),
        (
            "String",
            &["\"a\" if s != null", "K.S", "\"b\" | \"a\"", "\"b\"", "null | \"d\"", "\"d\""],
            &[3, 5],
        ),
        ("(Int, Int)", &["(1, 2)", "(1, K.X)", "(1 | 3, 2)", "(3, 2)", "(_, 4)", "(5, 4)"], &[1, 3, 5]),
        ("Char", &["'a' | 'b'", "97", "'b'", "'c'"], &[2]),
    ];
    for (selector, patterns, unreachable) in cases {
        let patterns: String = patterns.iter().map(|p| format!("  case {p} => 0\n")).collect();
        let text = format!("{objects}def f(s: {selector}) = s match\n{patterns}  case _ => 0\n");
        let first = objects.lines().count() + 2;
        let expected: Vec<_> =
            unreachable.iter().map(|i| (first + i, 30, "Unreachable case".to_owned())).collect();
        let Some(got) = warnings(&text) else { return };
        assert_eq!(got, expected, "{text}");
    }
}

/// Cases naming another object or enum case than a selector of its singleton type are E030
/// warnings, a case before a reachable one included; a wildcard after the selector's own case is
/// E030 on an object, E121 on an enum case, whose class is nullable.
#[test]
fn cases_of_other_objects_and_enum_cases_are_unreachable() {
    let unreachable = |l: usize| vec![(l, 30, "Unreachable case".to_owned())];
    let only_null =
        "Unreachable case except for null (if this is intentional, consider writing case null => instead).";
    let cases = [
        ("enum E { case A, B }\ndef f = E.A match\n  case E.A => 1\n  case E.B => 2\n", unreachable(4)),
        ("object O\nobject P\ndef g = O match\n  case P => 1\n  case O => 2\n", unreachable(4)),
        ("enum E { case A, B }\ndef k = E.B match\n  case _: E => 1\n  case E.B => 2\n", unreachable(4)),
        ("enum E { case A, B }\ndef h(e: E) = e match\n  case E.A => 1\n  case E.B => 2\n", vec![]),
        ("object O\ndef m = O match\n  case O => 1\n  case _ => 2\n", unreachable(4)),
        (
            "enum E { case A, B }\ndef n = E.A match\n  case E.A => 1\n  case _ => 2\n",
            vec![(4, 121, only_null.to_owned())],
        ),
    ];
    for (text, expected) in cases {
        let Some(got) = warnings(text) else { return };
        assert_eq!(got, expected, "{text}");
    }
}

/// A repeated stable identifier pattern, one whose constant an earlier alternative is, and
/// alternatives of enum cases the selector is not are E030 warnings, the alternatives as a case
/// before a reachable one; alternatives covering the selector are not.
#[test]
fn repeated_stable_identifiers_and_disjoint_alternatives_are_unreachable() {
    let unreachable = |l: usize| vec![(l, 30, "Unreachable case".to_owned())];
    let repeated = "object K:\n  val x = \"a\"\ndef c2(s: String) = s match\n  case K.x => 1\n  case K.x => 2\n  \
                    case _ => 3\n";
    let alternatives = "enum E { case A, B, C }\ndef r = E.A match\n  case E.B | E.C => 0\n  case E.A => 1\n";
    let covering = "enum E { case A, B, C }\ndef q = E.A match\n  case E.B | E.A => 0\n  case E.C => 1\n";
    let distinct = "object K:\n  val x = \"a\"\n  val y = \"b\"\ndef d(s: String) = s match\n  case K.x => 1\n  \
                    case K.y => 2\n  case _ => 3\n";
    let constants = "object K:\n  final val X = 2\n  val y: 3 = 3\ndef n(i: Int) = i match\n  case 1 | 2 => 1\n  \
                     case K.X => 2\n  case 3 | 4 => 3\n  case K.y => 4\n  case 4 | 5 => 5\n  case _ => 6\n";
    let cases = [
        (constants, [unreachable(6), unreachable(8)].concat()),
        (repeated, unreachable(5)),
        (alternatives, unreachable(3)),
        (covering, unreachable(4)),
        (distinct, vec![]),
    ];
    for (text, expected) in cases {
        let Some(got) = warnings(text) else { return };
        assert_eq!(got, expected, "{text}");
    }
}

/// The lines and columns (from 0) of the positions of the diagnostics of typing `text` alone with
/// code `code`, those of `level`, and their messages; none without the library.
fn points(text: &str, level: syntax::diag::Level, code: u16) -> Option<Vec<(usize, usize, String)>> {
    let diags = match typed_unit(text, Units::errors_first())? {
        Ok(typed) => typed.diags,
        Err(Fallback::Errors(d)) => d,
        Err(Fallback::Unsupported { what, .. }) => panic!("unsupported {what} in {text}"),
    };
    let point = |d: &syntax::diag::Diagnostic| {
        let at = d.offset.unwrap_or(d.start) as usize;
        let line_start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        (text[..at].matches('\n').count() + 1, at - line_start, d.message.clone())
    };
    let coded = |d: &&syntax::diag::Diagnostic| d.id.map_or(0, |id| id.code.number()) == code;
    Some(diags.items.iter().filter(|d| d.level == level).filter(coded).map(point).collect())
}

/// Cases after a wildcard, repeated literals, extractor patterns whose arguments an earlier one
/// of the same `unapply` covers, extractor patterns after a typed case of their type and a
/// wildcard after `true` and `false` are E030 warnings at dotty's positions, an extractor pattern
/// without a type test at its `(`; cases with guards or sub-cases cover nothing, literals of
/// other types and narrower argument patterns before wider ones warn not.
#[test]
fn literals_and_extractor_patterns_are_unreachable() {
    let cases: [(&str, &[(usize, usize)]); 15] = [
        (
            "import scala.language.experimental.subCases\ndef s(x: Option[Option[Int]]) = x match\n  \
             case Some(y) if y match case Some(1) => 1\n  case Some(z) => 2\n  case None => 3\n",
            &[],
        ),
        ("def a(x: Int) = x match\n  case _ => 1\n  case 2 => 2\n", &[(3, 7)]),
        ("def b(x: Int) = x match\n  case 1 => 1\n  case 1 => 2\n  case _ => 3\n", &[(3, 7)]),
        ("def c(x: Any) = x match\n  case 1 => 1\n  case 1.0 => 2\n  case 1L => 3\n  case _ => 4\n", &[]),
        ("def d = 1 match\n  case 2 => 1\n  case 1 => 2\n", &[]),
        (
            "def e(x: Option[Any]) = x match\n  case Some(_: List[Int]) => 1\n  case Some(_: List[Int]) => 2\n  \
             case _ => 3\n",
            &[(3, 7)],
        ),
        (
            "def f(x: Option[Int]) = x match\n  case Some(_) => 1\n  case Some(2) => 2\n  case None => 3\n",
            &[(3, 7)],
        ),
        (
            "def g(x: Option[Int]) = x match\n  case Some(2) => 1\n  case Some(_) => 2\n  case None => 3\n",
            &[],
        ),
        (
            "case class P(a: Int, b: String)\ndef h(x: P) = x match\n  case P(1, _) => 1\n  case P(1, \"a\") => 2\n  \
             case P(_, _) => 3\n",
            &[(4, 8)],
        ),
        (
            "object Ex { def unapply(x: Any): Option[Int] = None }\ndef i(x: Any) = x match\n  case Ex(1) => 1\n  \
             case Ex(1) => 2\n  case _ => 3\n",
            &[(4, 9)],
        ),
        (
            "def j(x: Any) = x match\n  case _: Option[?] => 1\n  case Some(1) => 2\n  case _ => 3\n",
            &[(3, 7)],
        ),
        (
            "def k(x: Option[Int]) = x match\n  case Some(1) if x.nonEmpty => 1\n  case Some(1) => 2\n  case _ => 3\n",
            &[],
        ),
        (
            "def l(x: (Int, Int)) = x match\n  case (1, _) => 1\n  case (1, 2) => 2\n  case _ => 3\n",
            &[(3, 7)],
        ),
        ("def m(b: Boolean) = b match\n  case true => 1\n  case false => 2\n  case _ => 3\n", &[(4, 7)]),
        ("def n(x: Long) = x match\n  case 1 => 1\n  case 1L => 2\n  case _ => 3\n", &[(3, 7)]),
    ];
    for (text, expected) in cases {
        let Some(got) = points(text, syntax::diag::Level::Warning, 30) else { return };
        let got: Vec<(usize, usize)> = got.into_iter().map(|(l, c, _)| (l, c)).collect();
        assert_eq!(got, expected, "{text}");
    }
}

/// A case of another enum value than the selector's, named by an imported identifier, is an E030
/// warning (#649).
#[test]
fn imported_enum_value_cases_are_unreachable() {
    let text = "enum E { case A, B }\nimport E.*\ndef z = A match { case A => 1; case B => 2 }\n";
    let Some(got) = points(text, syntax::diag::Level::Warning, 30) else { return };
    assert_eq!(got, [(3, 36, "Unreachable case".to_owned())]);
}

/// A warning's line, column and code.
type Warned = (usize, usize, u16);

/// The lines, columns and codes of the E029, E030 and E121 warnings of typing `text` alone.
fn match_warnings(text: &str) -> Option<Vec<Warned>> {
    let mut all = Vec::new();
    for code in [29, 30, 121] {
        let got = points(text, syntax::diag::Level::Warning, code)?;
        all.extend(got.into_iter().map(|(l, c, _)| (l, c, code)));
    }
    all.sort();
    Some(all)
}

/// Cases the spaces of the earlier cases cover are E030 warnings and a wildcard only `null`
/// reaches is E121, as dotty gives them (#110): `Some(_)` after `Some(true)` and `Some(false)`,
/// a wildcard after alternatives with `null`, `null` after a wildcard, an extractor whose typed
/// argument covers the selector's field, an extractor whose wildcard argument's type has no values
/// (`tests/warn/i20121`). Two extractor patterns of a case class do not cover it, nor do the
/// cases of a `this` selector's children named after it, nor `EmptyTuple` a `Tuple`, as for
/// dotty.
#[test]
fn cases_covered_by_the_spaces_of_earlier_cases_are_unreachable() {
    let cases: [(&str, &[Warned]); 10] = [
        (
            "def a(x: Option[Boolean]) = x match\n  case Some(true) => 1\n  case Some(false) => 2\n  \
             case Some(_) => 3\n  case None => 4\n",
            &[(4, 7, 30)],
        ),
        (
            "class A\nclass B\nclass C\ndef f2(s: A | B | C) = s match\n  case _: A => 0\n  \
             case _: C | null | _: B => 1\n  case _ => 3\n",
            &[(7, 7, 30)],
        ),
        (
            "class A\nclass B\ndef f3(s: A | B) = s match\n  case _: A =>\n  case _ =>\n  case _: B =>\n  \
             case null =>\n",
            &[(6, 7, 30), (7, 7, 30)],
        ),
        (
            "sealed trait Exp[T]\ncase class Fun[A, B](f: Exp[A => B]) extends Exp[A => B]\n\
             def eval(e: Fun[Int, Int]) = e match\n  case Fun(x: Exp[Int => String]) => 1\n  case _ => 2\n",
            &[(5, 7, 121)],
        ),
        (
            "def e(x: Either[Int, String]) = x match\n  case Left(_) => 1\n  case Right(_) => 2\n  case _ => 3\n",
            &[(4, 7, 121)],
        ),
        (
            "sealed trait T\ncase class P(a: Boolean) extends T\ncase object Q extends T\n\
             def b(x: T) = x match\n  case P(true) => 1\n  case Q => 2\n  case P(false) => 3\n  case _ => 4\n",
            &[],
        ),
        (
            "sealed trait TC {\n  final def neg: TC = this match {\n    case Neg(c) => c\n    case c: PTC => Neg(c)\n  }\n}\n\
             case class Neg(c: PTC) extends TC\nsealed trait PTC extends TC\ncase object Dummy extends PTC\n",
            &[],
        ),
        (
            "enum Color(rgb: Int) {\n  case Red extends Color(1)\n  case Green extends Color(2)\n  \
             final def code: Option[Int] = this match {\n    case Red => None\n    case _ => Some(rgb)\n  }\n}\n",
            &[],
        ),
        (
            "sealed trait T_A[A, B]\ntype X = T_A[Byte, Byte]\ncase class CC_B[A](a: A) extends T_A[A, X]\n\
             val v_a: T_A[X, X] = CC_B(null)\nval v_b = v_a match\n  case CC_B(_) => 0\n  case _ => 1\n",
            &[(6, 7, 30)],
        ),
        ("def m(self: Tuple) = self match\n  case EmptyTuple => 1\n  case _ => 2\n", &[]),
    ];
    for (text, expected) in cases {
        let Some(got) = match_warnings(text) else { return };
        assert_eq!(got, expected, "{text}");
    }
}

/// A match on a sealed trait whose result type a child's value infers is typed without a cyclic
/// reference to that value, by a typed pattern or by extractors, and warns not, as for dotty (#110).
#[test]
fn matches_whose_type_a_child_infers_are_not_cyclic() {
    for cases in
        ["case d: Dog => d.n.length\n    case _ => 0", "case Dog(n) => n.length\n    case Cat(n) => 0"]
    {
        let text = format!(
            "sealed trait Pet:\n  def tag = this match\n    {cases}\ncase class Dog(n: String) extends Pet:\n  \
             val t2 = tag\ncase class Cat(n: String) extends Pet\n"
        );
        let Some(got) = match_warnings(&text) else { return };
        assert_eq!(got, [], "{text}");
    }
}

/// A match in the body of an inline method is checked at the definition, as dotty does (#900):
/// E029 for a non-exhaustive one, also with an inline parameter or in a transparent method, and
/// E030; not an `inline` match, and the unchecked type test is not reported there.
#[test]
fn matches_of_inline_method_bodies_warn_at_the_definition() {
    let text = "object C:\n  inline def g(x: Option[Int]): Int = x match\n    case Some(v) => v\n  \
                inline def u(x: Any): Int = x match\n    case _: List[Int] => 1\n    case _ => 2\n  \
                inline def r(x: Option[Int]): Int = x match\n    case _ => 1\n    case Some(v) => 2\n  \
                transparent inline def t(x: Option[Int]): Int = x match\n    case Some(v) => v\n  \
                inline def i(inline x: Option[Int]): Int = x match\n    case Some(v) => v\n  \
                inline def m(x: Option[Int]): Int = inline x match\n    case Some(v) => v\n";
    let Some(got) = match_warnings(text) else { return };
    assert_eq!(got, [(2, 38, 29), (9, 9, 30), (10, 50, 29), (12, 45, 29)]);
    let Some(unchecked) = points(text, syntax::diag::Level::Warning, 92) else { return };
    assert_eq!(unchecked, []);
}

/// An `int` or `long` `/` or `%` of `scala.compiletime.ops` by zero is dotty's error `/ by zero`
/// at the operation's type tree: an infix one at its operator, an applied alias at its start,
/// and only the innermost of nested ones.
#[test]
fn compiletime_division_by_zero_is_an_error() {
    let ops = "import scala.compiletime.ops.int.*\nimport scala.compiletime.ops.long\n";
    let cases: [(&str, (usize, usize)); 6] = [
        ("val x: 1 / 0 = ???\n", (3, 9)),
        ("type T = 3 % 0\n", (3, 11)),
        ("type L = long./[1L, 0L]\n", (3, 9)),
        ("type F[N <: Int] = N / 0\nval a: F[2] = ???\n", (4, 7)),
        ("val c: 1 + (2 / 0) = ???\n", (3, 14)),
        ("def d = compiletime.constValue[4 % 0]\n", (3, 33)),
    ];
    for (code, (line, column)) in cases {
        let text = format!("{ops}{code}");
        let Some(got) = points(&text, syntax::diag::Level::Error, 0) else { return };
        assert_eq!(got, [(line, column, "/ by zero".to_owned())], "{code}");
    }
}

/// Overriding a `val` parameter of a library class is a warning, an error under `-source future`;
/// a parameter forwarded to it is neither, one without `override` is not supported.
#[test]
fn overrides_of_val_parameters_of_library_classes() {
    let nlrc = "scala.runtime.NonLocalReturnControl[Int]";
    let overriding = format!("class N extends {nlrc}(new Object, 1):\n  override val value = 2\n");
    let forwarding = format!("class K(override val key: AnyRef) extends {nlrc}(key, 1)\n");
    let unmarked = format!("class U extends {nlrc}(new Object, 1):\n  val value = 2\n");
    let future = "import scala.language.future\n";
    let message = "cannot override val parameter value value in class NonLocalReturnControl";
    let rejected = [(&*format!("{future}{overriding}"), message), (&*unmarked, "needs `override` modifier")];
    check(&rejected, &[&format!("{future}{forwarding}")]);
    let Some(got) = warnings(&overriding) else { return };
    assert_eq!(got, [(2, 0, message.to_owned())]);
}

#[test]
fn of_several_failing_candidates_the_largest_tree_is_found() {
    let defs = "trait Bar\ntrait Value\ntrait Sc[T]\ncase class U(s: String)\n";
    let head = "No given instance of type Sc[U] was found for parameter x of method summon in object Predef.\n\
                I found:\n\n    ";
    let poly = format!(
        "{defs}object Sc {{\n  given un[S](using Bar): Sc[S] = ???\n  given va[T <: Value]: Sc[T] = ???\n}}\n\
         object M {{ val m = summon[Sc[U]] }}\n"
    );
    let mono = format!(
        "{defs}object Sc {{\n  given un(using Bar): Sc[U] = ???\n  given va[T <: Value]: Sc[T] = ???\n}}\n\
         object M {{ val m = summon[Sc[U]] }}\n"
    );
    let poly_msg = format!(
        "{head}Sc.un[U](/* missing */summon[Bar])\n\nBut no implicit values were found that match type Bar."
    );
    let mono_msg = format!("{head}Sc.va[T]\n\nBut given instance va in object Sc does not match type Sc[U].");
    check(&[(&poly, &poly_msg), (&mono, &mono_msg)], &[]);
}

#[test]
fn a_later_implicit_parameter_of_a_named_type_is_not_shown_as_a_dummy() {
    let defs = "trait Bar\ntrait Baz\ntrait Sc[T]\ncase class U(s: String)\n";
    let sole = format!(
        "{defs}object Sc {{\n  given b[T](using Baz, Bar): Sc[T] = ???\n}}\nobject M {{ val m = summon[Sc[U]] }}\n"
    );
    let several = format!(
        "{defs}object Sc {{\n  given a(using Bar): Sc[U] = ???\n  given b[T](using Baz, Bar): Sc[T] = ???\n}}\n\
         object M {{ val m = summon[Sc[U]] }}\n"
    );
    let applied = format!(
        "{defs}object Sc {{\n  given b[T](using Baz, List[T]): Sc[T] = ???\n}}\nobject M {{ val m = summon[Sc[U]] }}\n"
    );
    let applied_msg =
        "Sc.b[U](/* missing */summon[Baz], ???)\n\nBut no implicit values were found that match type Baz.";
    check(&[(&sole, NO_SC), (&several, NO_SC), (&applied, applied_msg)], &[]);
}

#[test]
fn equally_large_failures_are_found_in_declaration_order_of_up_to_four_implicit_names() {
    let defs = "trait Bar\ntrait Baz\ntrait Sc[T]\ncase class U(s: String)\n";
    let givens = "  given zeta(using Bar): Sc[U] = ???\n  given alpha(using Baz): Sc[U] = ???\n";
    let four = format!("{defs}object Sc {{\n{givens}}}\nobject M {{ val m = summon[Sc[U]] }}\n");
    let others = "  given i1: Sc[Int] = ???\n  given i2: Sc[Long] = ???\n  given i3: Sc[Short] = ???\n";
    let more = format!("{defs}object Sc {{\n{others}{givens}}}\nobject M {{ val m = summon[Sc[U]] }}\n");
    let zeta = "Sc.zeta(/* missing */summon[Bar])\n\nBut no implicit values were found that match type Bar.";
    check(&[(&four, zeta), (&more, NO_SC)], &[]);
}

#[test]
fn missing_members_named_with_dollars() {
    let o = "object O { object Inner; val a = 1 }\nobject T:\n";
    check(
        &[
            (&format!("{o}  O.`a$b`\n"), "value a$b is not a member of object O"),
            (&format!("{o}  O.`a$`\n"), "value a is not a member of object O"),
            (&format!("{o}  O.`Inner$`\n"), "value Inner is not a member of object O"),
        ],
        &[],
    );
}

#[test]
fn level_zero_terms_and_this_in_quotes_are_errors() {
    let this = "access to Bar.this from wrong staging level:\n - the definition is at level 0,";
    let param = "access to parameter x from wrong staging level";
    let class = |body: &str| {
        format!(
            "import scala.quoted.*\nclass Bar:\n  def local = ()\n  def m(using Quotes): Expr[Unit] = {body}\n"
        )
    };
    let (local, this_local) = (class("'{ local }"), class("'{ this.local }"));
    let param_text = "import scala.quoted.*\nobject O:\n  def f(x: Int)(using Quotes): Expr[Int] = '{ x }\n";
    let accepted = "import scala.quoted.*
object O:
  def nested(using Quotes): Expr[Int] = '{ val z = 1; ${ Expr(1) } + z }
  def inner(using Quotes): Expr[Int] = '{ val z = 1; ${ '{ z + 1 } } }
  def lambda(using Quotes): Expr[Int => Int] = '{ (a: Int) => a + 1 }
  def cls(using Quotes): Expr[Int] = '{ class A { def p = q; def q = 1 }; new A().p }
  def fwd(using Quotes): Expr[Int] = '{ def f: Int = g; def g = 1; f }
  def spliced(x: Int)(using Quotes): Expr[Int] = '{ ${ Expr(x) } + 1 }
  def tagged[T](x: Expr[T])(using t: Type[T], q: Quotes): Expr[Option[T]] = '{ Some($x): Option[t.Underlying] }
  def imported(using Quotes): Expr[Int] = '{ import scala.math.max; max(1, 2) }
";
    let nested = "import scala.quoted.*\nobject Q { def f(using Quotes): Expr[Expr[Int]] = '{ '{ 1 } } }\n";
    let outer_quotes = "access to parameter x$1 from wrong staging level:\n - the definition is at level 0,\n - but the access is at level 1.\n\nHint: Nested quote needs a local context defined at level 1.";
    check(&[(&local, this), (&this_local, this), (param_text, param), (nested, outer_quotes)], &[accepted]);
}

/// Under `-Wnonunit-statement`, an unused value of a type defined in a package is an E176 warning
/// that shows the type by its full name, an alias of a package object included; the warning about
/// an infix call of a method not declared `infix` hides it.
#[test]
fn unused_values_of_package_types_are_warnings() {
    let lib = "//> using options -Wnonunit-statement\npackage lib:\n  class Assertion\n  \
        type Alias = Assertion\n  extension (x: Int) def shouldBe(y: Int): Alias = Assertion()\n";
    let infix =
        format!("{lib}object M:\n  import lib.shouldBe\n  def main(): Unit =\n    1 shouldBe 1\n    ()\n");
    let Some(typed) = typed_unit(&infix, Units::errors_first()) else { return };
    let Ok(typed) = typed else { panic!("{infix} not typed") };
    let shown: Vec<&str> = typed.diags.unique().iter().map(|d| d.message.as_str()).collect();
    assert!(matches!(shown[..], [m] if m.starts_with("Alphanumeric method shouldBe")), "{shown:?}");

    let lib = "//> using options -Wnonunit-statement\npackage p:\n  class C\n  type A = C\n  \
        def mk(): C = C()\n  def mkA(): A = C()\n  object O:\n    type B = C\n    \
        def mkB(): B = C()\n    def mkL(): List[A] = Nil\n";
    let main =
        "object M:\n  def main(): Unit =\n    p.mk()\n    p.mkA()\n    p.O.mkB()\n    p.O.mkL()\n    ()\n";
    let Some(got) = warnings(&format!("{lib}{main}")) else { return };
    let unused = |l: usize, t: &str| (l, 176, format!("unused value of type {t}"));
    let expected = [unused(13, "p.C"), unused(14, "p.A"), unused(15, "p.O.B"), unused(16, "List[p.A]")];
    assert_eq!(got, expected);

    let lib = "//> using options -Wnonunit-statement\npackage p:\n  class C\n  def mk: C = C()\n  \
        object O:\n    def mkL: List[C] = Nil\n";
    let main = "class K:\n  def k: Int = 1\n  def run(): Unit =\n    k\n    def loc: C = C()\n    loc\n    \
        p.mk\n    p.O.mkL\n    ()\nclass C\n";
    let Some(got) = warnings(&format!("{lib}{main}")) else { return };
    let expected = [
        unused(10, "(K.this.k : => Int)"),
        unused(12, "(loc : => C)"),
        unused(13, "(p.mk : => p.C)"),
        unused(14, "(p.O.mkL : => List[p.C])"),
    ];
    assert_eq!(got, expected);

    let opts = "//> using options -Wnonunit-statement\n";
    let library = format!(
        "{opts}object M:\n  def main(): Unit =\n    val v = List(1).view\n    v.force\n    \
         identity(scala.util.Try(1))\n    ()\n"
    );
    let Some(got) = warnings(&library) else { return };
    let force = "method force in trait View is deprecated since 2.13.0: Views no longer know about their \
                 underlying collection type; .force always returns an IndexedSeq";
    let expected = [
        unused(5, "(v.force : => scala.collection.IndexedSeq[Int])"),
        unused(6, "scala.util.Try[Int]"),
        (5, 0, force.to_owned()),
    ];
    assert_eq!(got, expected);
    let unstable = format!("{opts}object M:\n  def main(): Unit =\n    List(1).headOption\n    ()\n");
    let Some(got) = warnings(&unstable) else { return };
    assert_eq!(got, [unused(4, "Option[Int]")]);
}

/// Under `-Wnonunit-statement`, an unused value whose type has wildcard arguments is an E176
/// warning that shows them as dotty does: `?`, `? <: Hi`, `? >: Lo`, both bounds, nested.
#[test]
fn unused_values_of_wildcard_types_are_warnings() {
    let source = "//> using options -Wnonunit-statement\ncase class VE[T](t: T)\nclass S[T]:\n  \
        def check(t: T): List[VE[?]] = Nil\n  def upper: List[VE[? <: AnyVal]] = Nil\n  \
        def lower: List[VE[? >: Int]] = Nil\n  def both: Map[VE[? >: Null <: AnyRef], List[? <: Seq[?]]] = Map.empty\n  \
        def fn: (VE[?] => Int) = _ => 1\nobject M:\n  def main(): Unit =\n    val s = S[Int]()\n    \
        s.check(2)\n    s.upper\n    s.lower\n    s.both\n    s.fn\n    ()\n";
    let Some(got) = warnings(source) else { return };
    let unused = |l: usize, t: &str| (l, 176, format!("unused value of type {t}"));
    let expected = [
        unused(12, "List[VE[?]]"),
        unused(13, "(s.upper : => List[VE[? <: AnyVal]])"),
        unused(14, "(s.lower : => List[VE[? >: Int]])"),
        unused(15, "(s.both : => Map[VE[? >: Null <: AnyRef], List[? <: Seq[?]]])"),
        unused(16, "(s.fn : => VE[?] => Int)"),
    ];
    assert_eq!(got, expected);

    let long = "//> using options -Wnonunit-statement\npackage sttp.tapir.typelevel:\n  \
        trait ParamConcat[T, U] { type Out }\n  object ParamConcat:\n    \
        type Aux[T, U, TU] = ParamConcat[T, U] { type Out = TU }\n    \
        given t1[T, A, B]: Aux[Tuple1[T], (A, B), (T, A, B)] = new ParamConcat[Tuple1[T], (A, B)] { type Out = (T, A, B) }\n  \
        class ParamConcatTest:\n    implicitly[ParamConcat.Aux[Tuple1[String], (Long, Double), (String, Long, Double)]]\n";
    let Some(got) = warnings(long) else { return };
    let shown =
        "sttp.tapir.typelevel.ParamConcat.Aux[Tuple1[String], (Long, Double), (String, Long, Double)]";
    assert_eq!(got, [unused(8, shown)]);
}

#[test]
fn structural_parameters_of_abstract_types_through_a_bound() {
    check(
        &[(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O { def f[X, T <: AnyRef { def put(x: X): Int }](t: T, x: X) = t.put(x) }",
            "Structural access not allowed on method put because it has a parameter type with an unstable erasure",
        )],
        &["import scala.reflect.Selectable.reflectiveSelectable\n\
           trait C { type A <: AnyRef { def put(x: Int): Int } }\n\
           object O { def f(c: C)(a: c.A) = a.put(1) }"],
    );
}

#[test]
fn structural_members_of_a_type_bounded_by_itself() {
    check(
        &[(
            "type Semi[A] = A & { def combine(a: A): A }\n\
             def all[A <: Semi[A]](i: A, l: List[A]): A = l.foldLeft(i)(_.combine(_))",
            "",
        )],
        &[],
    );
}

/// dotty overflows its stack on each rejected program, reported or as a crash.
#[test]
fn types_bounded_by_themselves_through_an_alias_exceed_the_recursion_limit() {
    let rejected = [
        "type Semi[A] = A & { type R; def r: Int }\ndef f[A <: Semi[A]](x: A): x.R = ???\n",
        "import scala.reflect.Selectable.reflectiveSelectable\ntype Sem[A] = A & { def size: Int }\n\
         def f[A <: Sem[A]](i: A): Int = i.size\n",
        "type Sem[A] = A & Comparable[A]\ndef f[A <: Sem[A]]: Int = 1\n",
        "type Sem[A] = A & { def size: Int }\nclass K[A <: Sem[A]]\n",
        "type Sem[A] = A | String\ndef f[A <: Sem[A]](x: A): Any = x\n",
        "type Id[A] = A\ndef f[A <: Id[A]](x: A): Any = x\n",
        "type Sem[A] = A & Comparable[String]\ndef f[A <: Sem[B], B <: Sem[A]](x: A): Any = x\n",
        "type Sem[A] = A & Comparable[String]\ntrait T { type A <: Sem[A]; def a: A }\n",
    ];
    let accepted = [
        "type Cmp[A] = Comparable[A] & { def hashCode(): Int }\ndef f[A <: Cmp[A]](x: A): Int = x.compareTo(x)\n",
        "type Or[A] = List[A] | Comparable[A]\ndef f[A <: Or[A]](x: A): Any = x\n",
        "type Two[A, B] = A & Comparable[B]\ndef f[B, A <: Two[B, A]](x: A): Int = x.compareTo(x)\n",
        "type Sem[A] = A & Comparable[A]\ndef f[A <: List[? <: Sem[A]]](x: A): Any = x\n",
    ];
    check(&rejected.map(|t| (t, "Recursion limit exceeded")), &accepted);
}

#[test]
fn types_avoided_through_their_own_bound_are_refused() {
    let local = "object T {\n  def r[X](f: Int => X): X = f(1)\n  \
         val z = r { i => { type A <: Comparable[A]; val y = null.asInstanceOf[A]; y } }\n}\n";
    check(&[(local, "Recursion limit exceeded")], &[]);
    let def = "object T {\n  def r[X](f: [A <: Comparable[A]] => A => X): X = f(\"s\")\n  ";
    let rejected =
        ["(x: A) => x", "(x: A) => List(x)", "(x: A) => new Comparable[A] { def compareTo(y: A) = 0 }"]
            .map(|body| format!("{def}val z = r([A <: Comparable[A]] => {body})\n}}\n"));
    check(&rejected.each_ref().map(|t| (t.as_str(), "")), &[]);
    let mutual = "object T {\n  def r[X](f: [A <: List[B], B <: List[A]] => (A, B) => X): X = f(Nil, Nil)\n  \
         val z = r([A <: List[B], B <: List[A]] => (x: A, y: B) => x)\n}\n";
    let given = "object T {\n  def r[X](f: [A <: Comparable[A]] => A => X): X = f(\"s\")\n  \
         val z = r([A <: Comparable[A]] => (x: A) => x.compareTo(x))\n}\n";
    check(&[(mutual, "")], &[given]);
}

#[test]
fn objects_and_anonymous_classes_not_conforming_to_a_refined_parent_self_type_are_e058_errors() {
    let lib = "trait Env { type Q }\ntrait S8 { self: Env { def extra: Int } => }\n";
    let error = "does not conform to self type Env{def extra: Int}\nof parent trait S8";
    let rejected = [
        "object O extends Env, S8 { type Q = Int }\n",
        "object O extends Env, S8 { type Q = Int; def extra = \"a\" }\n",
        "class C extends Env, S8 { type Q = Int; def extra(i: Int) = 1 }\n",
        "def f = new Env with S8 { type Q = Int; def extra = \"a\" }\n",
        "def f = { object O extends Env, S8 { type Q = Int }; O }\n",
    ]
    .map(|t| format!("{lib}{t}"));
    check(&rejected.each_ref().map(|t| (t.as_str(), error)), &[]);
    let plain = ["object M:\n  val a = new A {}\n", "object O extends A\n"]
        .map(|t| format!("trait B\ntrait A {{ self: B => }}\n{t}"));
    let error = "does not conform to self type B\nof parent trait A";
    check(&plain.each_ref().map(|t| (t.as_str(), error)), &[]);

    let Some(Err(Fallback::Errors(d))) = typed(&rejected[0]) else { return };
    let first = d.unique()[0];
    assert_eq!(first.id.map(|id| id.code.number()), Some(58));
    assert_eq!(first.offset, rejected[0].find("O extends").map(|at| at as u32));
}

/// dotty calls `S.this.extra(3)`, and rejects `3.extra` if `extra` takes no argument.
#[test]
fn a_member_of_a_refined_self_type_hides_outer_extension_methods() {
    let lib = "import scala.reflect.Selectable.reflectiveSelectable\ntrait Env\n\
               extension (i: Int) def extra: Int = i + 1000\n";
    let refused = [
        "trait S { self: Env { def extra(i: Int): Int } => def x = 3.extra }\n",
        "trait S { self: Env { def extra: Int => Int } => def x = 3.extra }\n",
        "trait S { self: Env { def extra: Int } => def x = 3.extra }\n",
    ];
    for text in refused.map(|t| format!("{lib}{t}")) {
        if universe().is_some() {
            assert!(outcome(&text).is_err(), "{text}");
        }
    }
    check(&[], &[&format!("{lib}trait S {{ self: Env {{ def other: Int }} => def x = 3.extra + other }}\n")]);
}

#[test]
fn simple_names_of_a_refined_self_type_need_a_selectable() {
    let text = "trait Env\ntrait S8 { self: Env { def extra: Int } => def r = extra }\n";
    if universe().is_some() {
        assert!(outcome(text).is_err(), "{text}");
    }
    check(&[], &[&format!("import scala.reflect.Selectable.reflectiveSelectable\n{text}")]);
}

#[test]
fn structural_parameters_of_a_recursive_bound_member() {
    check(
        &[(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O { def f[T <: AnyRef { type A; def a: A; def id(x: A): A }](t: T) = t.id(t.a) }",
            "Structural access not allowed on method id because it has a parameter type with an unstable erasure",
        )],
        &["import scala.reflect.Selectable.reflectiveSelectable\n\
           object O { def f[T <: AnyRef { type A; def a: A }](t: T): t.A = t.a }"],
    );
}

#[test]
fn structural_members_of_a_recursive_bound_over_a_class_type_member() {
    let boxed = "import scala.reflect.Selectable.reflectiveSelectable\n\
                 trait Box { type A; def put(x: A): Unit }\n";
    check(
        &[(
            &format!("{boxed}object O {{ def h[T <: Box {{ def a: A }}](m: () => T) = m().put(m().a) }}"),
            PLAIN_MISMATCH,
        )],
        &[
            &format!("{boxed}object O {{ def g[T <: Box {{ def a: A }}](t: T): t.A = t.a }}"),
            &format!("{boxed}object O {{ def f[T <: Box {{ def a: A }}](t: T): Unit = t.put(t.a) }}"),
        ],
    );
}

#[test]
fn structural_members_of_a_refined_intersection_over_a_part_s_type_member() {
    let boxed = "import scala.reflect.Selectable.reflectiveSelectable\n\
                 trait Box { type A; def put(x: A): Unit }\ntrait Other { def o: Int }\n";
    check(
        &[],
        &[
            &format!(
                "{boxed}object O {{ def f[T <: (Box & Other) {{ def a: A }}](t: T): Int = {{ t.put(t.a); t.o }} }}"
            ),
            &format!("{boxed}object O {{ def g[T <: (Other & Box) {{ def a: A }}](t: T): t.A = t.a }}"),
        ],
    );
}

#[test]
fn structural_members_of_a_refined_intersection_whose_parts_both_declare_the_type_member() {
    let selectable = "import scala.reflect.Selectable.reflectiveSelectable\ntrait Box { type A }\n";
    let other = format!("{selectable}trait Other {{ type A <: String }}\n");
    check(
        &[(
            &format!("{other}object O {{ def k[T <: (Box & Other) {{ def a: A }}](t: T): t.A = \"x\" }}"),
            "Required: t.A",
        )],
        &[
            &format!(
                "{other}object O {{ def m[T <: (Box & Other) {{ def a: A }}](t: T): Int = t.a.length }}"
            ),
            &format!("{other}object O {{ def k[T <: (Box & Other) {{ def a: A }}](t: T): t.A = t.a }}"),
            &format!("{other}object O {{ def g[T <: Box & Other](t: T)(a: t.A): String = a }}"),
            &format!(
                "{selectable}trait Sub extends Box {{ type A = Int }}\n\
                 object O {{ def f[T <: (Box & Sub) {{ def a: A }}](t: T): Int = t.a + 1 }}"
            ),
            &format!(
                "{selectable}trait X extends Box\ntrait Y extends Box\n\
                 object O {{ def h[T <: (X & Y) {{ def a: A }}](t: T): t.A = t.a }}"
            ),
        ],
    );
}

#[test]
fn joint_members_of_aliases_of_different_types_are_refused() {
    let traits = "trait B { type T = Int }\ntrait C { type T = String }\ntrait E { type T = Int }\n\
                  trait D { type T <: CharSequence }\ntrait I { type T <: Int }\n";
    check(
        &[
            (&format!("{traits}object O {{ def f[X <: B & C](x: X)(a: x.T): x.T = a }}"), "member"),
            (&format!("{traits}object O {{ def f[X <: C & I](x: X)(a: x.T): x.T = a }}"), "member"),
            (&format!("{traits}object O {{ def f[X <: I & C](x: X)(a: x.T): x.T = a }}"), "member"),
        ],
        &[
            &format!("{traits}object O {{ def f[X <: B & E](x: X)(a: x.T): Int = a }}"),
            &format!("{traits}object O {{ def m[X <: D & C](x: X)(a: x.T): String = a }}"),
        ],
    );
}

#[test]
fn an_ill_kinded_lambda_applied_to_itself_through_a_joint_member_ends() {
    let text = "trait A { type L[X[_]] }\ntrait B { type L }\ntrait C { type M <: A }\ntrait D { type M >: B }\n\
                object Test {\n  def test(x: C with D): Unit = {\n    def f(y: x.M)(z: y.L[y.L]) = z\n    \
                f(new B { type L[F[_[_]]] = F[F] })(1)\n  }\n}";
    if universe().is_some() {
        assert!(outcome(text).is_err());
    }
}

#[test]
fn structural_members_of_a_bound_of_a_bound() {
    let selectable = "import scala.reflect.Selectable.reflectiveSelectable\n";
    check(
        &[],
        &[
            &format!(
                "{selectable}object O {{ def h[U <: AnyRef {{ val b: String }}, T <: U](t: T): String = t.b }}"
            ),
            &format!(
                "{selectable}object O {{ def k[V <: AnyRef {{ def c(n: Int): Int }}, U <: V, T <: U](t: T): Int = t.c(41) }}"
            ),
        ],
    );
}

#[test]
fn structural_methods_of_dependent_results() {
    check(
        &[(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             object O { def f(t: AnyRef { def get(x: String): x.type }): String = t.get(\"a\") }",
            "Structural access not allowed on method get because it has a method type with inter-parameter dependencies",
        )],
        &["import scala.reflect.Selectable.reflectiveSelectable\n\
           object O { def f(s: String)(t: AnyRef { def get(x: String): s.type }): String = t.get(s) }"],
    );
}

/// A call of a structural method whose result depends on its parameter, with an argument of
/// another type, reports only the argument's mismatch, as dotty reports only E007 at the `1`.
#[test]
fn structural_call_of_a_dependent_result_reports_its_argument_first() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.reflect.Selectable.reflectiveSelectable\n\
                object O { def f(t: AnyRef { def get(x: String): x.type }) = t.get(1) }";
    assert_eq!(outcome(text), Err("Found:    (1 : Int)\nRequired: String".to_owned()));
}

#[test]
fn structural_methods_of_dependencies_through_aliases() {
    let dependent = "Structural access not allowed on method get because it has a method type with inter-parameter dependencies";
    let program = |get: &str, call: &str| {
        format!(
            "import scala.reflect.Selectable.reflectiveSelectable\n\
             class C {{ type S = String; type I }}\n\
             object O {{ def f(t: AnyRef {{ {get} }}, c: C)(i: c.I) = {call} }}"
        )
    };
    let rejected = [
        program("def get(y: C)(z: Int): y.I", "t.get(c)(1)"),
        program("def get(y: C)(z: y.I): Int", "t.get(c)(i)"),
        program("def get(y: C, z: y.I): Int", "t.get(c, i)"),
    ];
    let accepted = [
        program("def get(y: C): y.S", "t.get(c)"),
        program("def get(y: C)(z: Int): y.S", "t.get(c)(1)"),
        program("def get(y: C)(z: y.S): Int", "t.get(c)(\"a\")"),
    ];
    let accepted: Vec<&str> = accepted.iter().map(String::as_str).collect();
    check(&[], &accepted);
    if universe().is_none() {
        return;
    }
    for p in &rejected {
        assert_eq!(outcome(p), Err(dependent.to_owned()), "{p}");
    }
}

#[test]
fn a_class_whose_parents_are_typed_may_derive_from_any_class_in_match_type_reduction() {
    let recursive = "class P[T]\nclass Q[T <: P[Any]] extends P[R[T]]\ntype R[U] = U match\n  case Q[t] => R[t]\n  case P[t] => t\n";
    let unsound = "class P[T]\nclass Q[T <: P[String]] extends P[R[T]]\ntype R[U] = U match\n  case Q[t] => Int\n  case P[t] => t\ndef up(q: Q[Q[P[String]]]): P[String] = q\n";
    let reducing = "class P[T]\ntype S[U] = U match\n  case P[t] => String\n  case Any => Int\nclass Q extends P[S[P[Int]]]\nclass Q2[T <: P[Int]] extends P[S[T]]\ndef up(q: Q): P[String] = q\ndef up2(q: Q2[P[Int]]): P[String] = q\n";
    let final_class = "class P[T]\nfinal class F\ntype R[U] = U match\n  case F => Int\n  case Any => String\nclass Q extends P[R[Q]]\ndef up(q: Q): P[String] = q\n";
    let in_trait = "class P[T]\nclass C\ntype R[U] = U match\n  case C => Int\n  case Any => String\ntrait Q extends P[R[Q]]\ndef up(q: Q): P[String] = q\n";
    let budget = "unsupported match type reduction over the reduction budget";
    let may_reduce = "unsupported match type that may reduce";
    let rejected = [
        (recursive, budget),
        (unsound, "Required: P[String]"),
        (final_class, may_reduce),
        (in_trait, may_reduce),
    ];
    let bounded = "class P[T]\ntype R[U] <: String = U match\n  case Int => \"a\"\n  case _ => \"b\"\nclass Q[T] extends P[R[T]]\ntype M[U] = U match\n  case Q[t] => Int\n  case P[t] => String\ndef m: M[P[Int]] = \"reduced\"\ndef s: String = m\n";
    check(&rejected, &[reducing, bounded]);
}

/// A refusal that stands for dotty's error and ends typing is reported as that error, at dotty's
/// line and column (scala-cli 3.9.0, the column counted from 0): `19680b.scala` and `i6335.scala` of dotty's `tests/neg`,
/// a missing argument, a call of an overload with too many arguments, and missing givens: at the
/// end of the tree that takes it (`i3630.scala`), of a block's result, and at the class of a
/// deferred given.
#[test]
fn final_refusals_of_dotty_errors_are_reported_as_the_errors() {
    let cases = [
        ("def Test = List(1,2)(\"hello\")\n", 7, (1, 21)),
        ("case class Boo(i: Int) extends AnyVal\nval b: AnyRef = Boo(1)\n", 7, (2, 19)),
        ("object A1:\n  def f(a: Int, b: Int) = a + b\n  val y = f(a = 1)\n", 171, (3, 11)),
        ("object A5:\n  def f(a: Int) = a\n  def f(a: String) = a\n  val y = f(1, 2)\n", 134, (4, 10)),
        ("class U { Array(Array(2), Array(\"a\")) }\n", 172, (1, 37)),
        ("def f = {\n  val x = 1\n  implicitly[String]\n}\n", 172, (3, 20)),
        (
            "import scala.compiletime.deferred\ntrait Ord[T]\ntrait Sorted:\n  type Element\n  \
             given Ord[Element] = deferred\nclass SortedInt extends Sorted:\n  type Element = Int\n",
            172,
            (6, 6),
        ),
    ];
    for (text, code, (line, column)) in cases {
        let Some(typed) = typed(text) else { return };
        let Err(Fallback::Errors(diags)) = typed else { panic!("not rejected: {text}") };
        let line_start: u32 = text.split_inclusive('\n').take(line - 1).map(|l| l.len() as u32).sum();
        let errors: Vec<_> = diags.unique().iter().map(|d| (d.id.map(|i| i.code as u32), d.offset)).collect();
        assert_eq!(errors, [(Some(code), Some(line_start + column))], "{text}");
    }
}

/// A selection of an inaccessible member whose extension method in scope does not take the
/// qualifier calls a given extension method of the qualifier's implicit scope (`i7375.scala` of
/// dotty's `tests/pos`).
#[test]
fn inaccessible_members_fall_back_to_given_extensions_after_extensions_in_scope() {
    check(
        &[],
        &["trait Entity[M, T]:
  extension (me: M) def greet(sender: T)(using Entity[T, M]): String
  extension (me: M) def name(): String

class Greeting(private val name: String)
object Greeting:
  given Entity[Greeting, Greeted]:
    extension (me: Greeting) def greet(sender: Greeted)(using Entity[Greeted, Greeting]) = sender.name()
    extension (me: Greeting) def name() = me.name

class Greeted(private val name: String)
object Greeted:
  given Entity[Greeted, Greeting]:
    extension (me: Greeted) def greet(sender: Greeting)(using Entity[Greeting, Greeted]) = sender.name()
    extension (me: Greeted) def name() = me.name\n"],
    );
}

/// A method eta-expands to an erased function type whose parameters are erased as its own, and
/// a function type whose parameters are erased otherwise does not conform (#770,
/// `multiple-args.scala` and `multiple-args-consume.scala` of dotty's `tests/neg`).
#[test]
fn eta_expansions_to_erased_function_types() {
    let defs = "//> using options -language:experimental.erasedDefinitions
def foo(x: Int, erased y: Int): Int = x
def bar(erased x: Int, y: Int): Int = y
def consumeFoo(f: (erased x: Int, y: Int) => Int) = f(0, 1)
val barF: (x: Int, erased y: Int) => Int = foo\n";
    let typed = format!(
        "{defs}val fooF: (x: Int, erased y: Int) => Int = foo
val barG: (erased x: Int, y: Int) => Int = bar
val a = consumeFoo(bar)\n"
    );
    let swapped = format!("{defs}val fooG: (erased x: Int, y: Int) => Int = foo\n");
    let consumed = format!("{defs}val b = consumeFoo(foo)\n");
    let plain = format!("{defs}val e: (x: Int, y: Int) => Int = foo\n");
    let value = format!("{defs}val d = consumeFoo(barF)\n");
    let found = "Found:    (x: Int, erased y: Int) => Int\nRequired: ";
    let swapped_error = format!("{found}(erased x: Int, y: Int) => Int");
    let plain_error = format!("{found}(x: Int, y: Int) => Int");
    let value_error =
        "Found:    (barF : (x: Int, erased y: Int) => Int)\nRequired: (erased x: Int, y: Int) => Int";
    check(
        &[
            (&swapped, &swapped_error),
            (&consumed, &swapped_error),
            (&plain, &plain_error),
            (&value, value_error),
        ],
        &[&typed],
    );
}

/// A method reference against a singleton type is not eta-expanded, where dotty reports a missing
/// argument list (E178; `i803.scala` of dotty's `tests/neg`).
#[test]
fn method_references_against_singleton_types_are_not_eta_expanded() {
    let text = "class Foo:
  val default = this
  def foo(a: Int)(b: Foo = default): b.type = b
  val s2: default.type = foo(1)\n";
    check(&[(text, "missing argument list for method foo in class Foo")], &[]);
}

/// Two eta-expansions that do not conform are both reported, at their method references
/// (`multiple-args.scala` of dotty's `tests/neg`).
#[test]
fn eta_expansion_mismatches_are_reported_at_the_method() {
    let text = "//> using options -language:experimental.erasedDefinitions
def foo(x: Int, erased y: Int): Int = x
def bar(erased x: Int, y: Int): Int = y
val fooG: (erased x: Int, y: Int) => Int = foo
val barF: (x: Int, erased y: Int) => Int = bar\n";
    let Some(got) = typed(text) else { return };
    let Err(Fallback::Errors(d)) = got else { panic!("{text}: not rejected") };
    let starts: Vec<u32> = d.unique().iter().map(|d| d.start).collect();
    let method = |line: &str| (text.find(line).expect("the line") + line.len() - 3) as u32;
    assert_eq!(starts, [method("Int = foo"), method("Int = bar")], "{text}");
}

/// A method of two parameters, also a polymorphic one, is eta-expanded to a function of one pair
/// (`i19415.scala` of dotty's `tests/pos`).
#[test]
fn eta_expansions_with_parameter_untupling_are_accepted() {
    check(
        &[],
        &[
            "case class Both[A, B](a: A, b: B)
def map[T](f: ((String, Int)) => T): T = ???
val x: Both[String, Int] = map(Both.apply)\n",
            "class Foo:
  def foo(f: ((Int, Int)) => Int) = f
  def bar(x: Int, y: Int) = x + y
  foo(bar)\n",
        ],
    );
}

/// A method of two parameters is not converted as a function of two where a single abstract method
/// type of one parameter that is no pair is expected: its parameters take their types from there (#1544).
#[test]
fn method_references_of_another_arity_are_not_converted() {
    let defs = "trait Sam:
  def run(x: Int): Int
trait Pairs:
  def run(x: (Int, String)): Int
given Conversion[(Int, String) => Int, Sam] = f => x => f(x, \"abc\")
def plus(a: Int, b: String): Int = a + b.length
def m(f: Sam): Int = f.run(5)
def p(f: Pairs): Int = f.run((5, \"a\"))\n";
    let refused = format!("{defs}val x = m(plus)\n");
    let accepted = format!("{defs}val x = p(plus)\n");
    check(&[(&refused, "Wrong number of parameters, expected: 1")], &[&accepted]);
}

/// A method reference where a single abstract method type of another number of parameters is
/// expected, also below a type variable or in a union, is not converted either (#1544).
#[test]
fn method_references_are_not_converted_to_methods_of_other_parameters() {
    let sam = "trait Three:\n  def run(a: Int, b: Int, c: Int): Int\n\
               given Conversion[(Int, Int) => Int, Three] = f => (a, b, c) => f(a, b) + c\n\
               given Conversion[Int => Int, Runnable] = f => () => println(f(3))\n\
               def one(a: Int): Int = a\ndef two(a: Int, b: Int): Int = a + b\n";
    let three = "Wrong number of parameters, expected: 3";
    check(
        &[
            (&format!("{sam}val x: Three = two\n"), three),
            (&format!("{sam}val x: Three | Null = two\n"), three),
            (&format!("{sam}def m[A <: Three](a: A): Int = a.run(1, 2, 3)\nval x = m(two)\n"), three),
            (&format!("{sam}val x: Runnable = one\n"), "Wrong number of parameters, expected: 0"),
        ],
        &[&format!("{sam}val f: (Int, Int) => Int = two\nval x: Three = f\n")],
    );
}

/// A method reference for a single abstract method type with type refinements or of the library
/// is warned about unless its class is `@FunctionalInterface` (#1544).
#[test]
fn method_references_for_refined_and_library_interfaces_are_warned_about() {
    let text = "trait Sam:
  type A
  def run(a: A): Int
def f(x: Int): Int = x
def g(x: String): Int = 1
def h(t: Thread, e: Throwable): Unit = ()
val refined: Sam { type A = Int } = f
val comparable: Comparable[String] = g
val handler: Thread.UncaughtExceptionHandler = h
";
    let Some(warned) = warnings(text) else { return };
    let text = |m: &str, class: &str| {
        format!(
            "method {m} is eta-expanded even though {class} does not have the @FunctionalInterface annotation."
        )
    };
    let expected = [(7, 0, text("f", "Sam{type A = Int}")), (8, 0, text("g", "Comparable[String]"))];
    assert_eq!(warned, expected);
}

/// The implicit of a partial application is searched with the type argument the expected function
/// result gives; without one the arguments leave `Int | Byte`, which no implicit serves (#1350).
#[test]
fn implicits_of_partial_applications_know_the_expected_result() {
    let defs = "final class Sample[-R, +A](val value: A)\n\
                def shrink[A](smallest: A)(a: A)(using I: Integral[A]): Sample[Any, A] = Sample(I.plus(a, smallest))\n\
                val bytes = List(1, 2).map(r => r.toByte)\n";
    let expected = format!("{defs}val xs: List[Sample[Any, Byte]] = bytes.map(shrink(0))\n");
    let open = format!("{defs}val xs = bytes.map(shrink(0))\n");
    check(&[(&open, "No given instance of type Integral[")], &[&expected]);
}

/// The result of a partial application that names a type member of its parameter (`k.T`) is
/// avoided in the inferred function result by the member's bound, not by `K.T` (#1350).
#[test]
fn dependent_results_of_partial_applications_are_avoided() {
    let defs = "trait K { type T; type H[X] <: Seq[X]; def t: T; def h: H[Int] }\n\
                def curried(n: Int)(k: K)(y: Int): k.T = k.t\n\
                def list(n: Int)(k: K): List[k.T] = List(k.t)\n\
                def applied(n: Int)(k: K): Option[k.H[Int]] = Some(k.h)\n";
    let inferred = |f: &str| {
        format!("{defs}def expand(ks: List[K]) = {{\n  val fs = ks.map({f}(1))\n  val n: Nothing = fs\n}}\n")
    };
    check(
        &[
            (&inferred("curried"), "List[Int => Any]"),
            (&inferred("list"), "List[List[Any]]"),
            (&inferred("applied"), "List[Option[Seq[Int]]]"),
        ],
        &[],
    );
}

/// `NotGiven[Contra[L]]` holds beside a `given [A >: L <: U]: Contra[A]` of a contravariant
/// `Contra`, whose `A` becomes `U` in the type of `NotGiven.amb1`, but not beside one without
/// bounds; a `summon` finds the bounded one and reports its bounds (#1323).
#[test]
fn not_given_instantiates_the_type_arguments_of_what_it_finds() {
    let defs = "import scala.util.NotGiven\ntrait Contra[-A] { def name: String }\n";
    let bounded = "trait T[L, U] {\n  \
                   given hi: [A >: L <: U] => Contra[A] = new Contra[A] { def name = \"hi\" }\n";
    let summoned = format!("{defs}{bounded}  def q: String = summon[Contra[L]].name\n}}\n");
    let negated = format!("{defs}{bounded}  def q = summon[NotGiven[Contra[L]]]\n}}\n");
    let free = format!(
        "{defs}given hi: [A] => Contra[A] = new Contra[A] {{ def name = \"hi\" }}\n\
         def q = summon[NotGiven[Contra[Int]]]\n"
    );
    check(&[(&free, "No given instance of type scala.util.NotGiven[Contra[Int]]")], &[&negated]);
    check_codes(&[(&summoned, &[(57, ".name")])]);
}

/// Conversions that remain ambiguous after what is expected of their member are refused, as two
/// whose `get` has no expected type or widens to it, or of which the only `plus` with a `Long`
/// result takes other arguments (#1348).
#[test]
fn views_ambiguous_by_the_expected_type_of_their_member_are_refused() {
    let text = |expected: &str| {
        format!(
            "import scala.language.implicitConversions\nclass Src\nclass Ints {{ def get: Int = 1 }}\n\
             class Longs {{ def get: Long = 2L }}\nimplicit def ints(s: Src): Ints = new Ints\n\
             implicit def longs(s: Src): Longs = new Longs\nval l{expected} = (new Src).get\n"
        )
    };
    let overloaded = "import scala.language.implicitConversions\nclass Src\n\
                      class A { def plus(x: Int): String = \"\"; def plus(x: String): Long = 2L }\n\
                      class B { def plus(x: Int): String = \"\" }\n\
                      implicit def a(s: Src): A = new A\nimplicit def b(s: Src): B = new B\n\
                      val l: Long = (new Src).plus(1)\n";
    let refusal = "ambiguous implicit conversions";
    check(
        &[
            (&text(""), refusal),
            (&text(": Long"), refusal),
            (overloaded, "value plus is not a member of Src"),
        ],
        &[&text(": Int"), &text(": String | Int")],
    );
}

/// An intersection conforms to a type of several refinements when its operands give them
/// together (`i12306.scala` of dotty's `tests/pos`).
#[test]
fn intersections_conform_to_refinements_their_operands_give_together() {
    check(
        &[],
        &["class Record(elems: Map[String, Any]) extends Selectable:
  val fields = elems.toMap
  def selectDynamic(name: String): Any = fields(name)
extension [A <: Record] (a: A)
  def join[B <: Record](b: B): A & B = new Record(a.fields ++ b.fields).asInstanceOf[A & B]
type Person = Record { val name: String; val age: Int }
type Child = Record { val parent: String }
type PersonAndChild = Record { val name: String; val age: Int; val parent: String }
def hello(person: Person, child: Child) =
  val v1: PersonAndChild = person.join(child)\n"],
    );
}

/// A type parameter with an explicit lower bound `Nothing` is compared as one without (part of
/// `i24097-b.scala` of dotty's `tests/pos`).
#[test]
fn explicit_lower_bounds_nothing_constrain_as_none() {
    check(
        &[],
        &["trait TypeMap[+A]:
  def union[B](that: TypeMap[B]): TypeMap[A & B] = ???
def f[R >: Nothing](env: TypeMap[R], m: TypeMap[Int]): TypeMap[Int & R] = m.union(env)\n"],
    );
}

/// A comparison with the lower bound of a type parameter (`R >: Null`) does not constrain a type
/// variable on its left (#780); a constructor variable is constrained in a comparison of its own
/// after a singleton was widened (`20519.scala`, `i8067.scala` of dotty's `tests/pos`).
#[test]
fn lower_bounds_of_parameters_constrain_no_variable() {
    check(
        &[],
        &[
            "trait TypeMap[+A]:
  def union[B](that: TypeMap[B]): TypeMap[A & B] = ???
def f[R >: Null](env: TypeMap[R], m: TypeMap[Int]): TypeMap[Int & R] = m.union(env)\n",
            "class Box[T](val value: T)
def boo[F[_], A](e: F[Box[A]]): F[A] = ???
type Result[G[_], B] = G[Box[B]]
def main =
  val b: Result[Option, Int] = ???
  val c = boo(b)
  c: Option[Int]\n",
            "trait Tc[F[_]]
type OfString[G[_]] = G[String]
def foo[A[_]](fs: A[String])(implicit f: Tc[A]): A[String] = ???
def bar[B[_]](fs: OfString[B]): B[String] = foo(fs)(new Tc[B] {})\n",
        ],
    );
}

/// An anonymous class without parents takes a refined expected type as its parent, its
/// refinements as members under `experimental.modularity` (`typeclasses.scala` of dotty's
/// `tests/pos`).
#[test]
fn anonymous_classes_extend_refined_expected_types() {
    check(
        &[],
        &["//> using options -source future -language:experimental.modularity
trait Ord:
  type Self
  extension (x: Self) def compareTo(y: Self): Int

def descending[T](using asc: T is Ord): T is Ord = new:
  extension (x: T) def compareTo(y: T) = asc.compareTo(y)(x)
def descending2[T](using asc: Ord { type Self = T }): Ord { type Self = T } = new:
  extension (x: T) def compareTo(y: T) = asc.compareTo(y)(x)\n"],
    );
}

/// The refusal of a mismatch that may be the typer's own.
const DOUBTFUL_MISMATCH: &str = "unsupported adaptation dotty may make";

/// Mismatches the typer cannot tell from its own failures are refused, not reported as dotty's
/// error, from dotty's `tests/pos`: an intersection of type variables (`i19999.scala`),
/// recursive refinements (`i9667.scala`). A ground match type in a type argument reduces as
/// dotty's (`List[M[List[Int]]]` to `List[String]`), and the parameter of a dependent function's
/// result conforms to its approximation (`i4906.scala`).
#[test]
fn doubtful_mismatches_are_refused() {
    let dependent = "object Test {
  trait A
  trait TestConstructor2[D] { trait TestConstructor3[E] }
  val v4: (f: TestConstructor2[A]) => (g: f.TestConstructor3[A]) => Unit = {f => ???}
}\n";
    let programs = [
        "class InIntersection[I, A]
def derived[A, R0]: InIntersection[A & R0, A] = new InIntersection[A & R0, A]
var x: InIntersection[Int & String, Int] = derived\n",
        "val bar = new reflect.Selectable {
  type B
  val y: B = ???
}
val bar1: reflect.Selectable { type B; val y: this.B } = bar\n",
        "object U:
  def k[X](x: X): T.M[X] = ???
  def w = List(k(T.s))
  val l: List[String] = w
object T:
  trait Z
  sealed trait S
  val s: S = null
  type M[X] = X match { case Z => Int; case _ => String }\n",
    ];
    let reduced = "type M[X] = X match { case IndexedSeq[a] => a; case _ => String }
def k[X](x: X): M[X] = ???
def w = List(k(List(1)))
val l: List[String] = w\n";
    let rejected: Vec<(&str, &str)> = programs.iter().map(|p| (*p, DOUBTFUL_MISMATCH)).collect();
    check(&rejected, &[reduced, dependent]);
}

/// Inline givens among the implicits `summonInline` and `summonAll` find are typed
/// (`i23774typeclass.scala` of dotty's `tests/pos`).
#[test]
fn derived_folds_of_a_covariant_enum_are_typed() {
    let program = r#"import scala.compiletime.{erasedValue, summonInline}
import scala.deriving.Mirror

enum Expr[+T]:
  case UpcastToIterable[T, C <: Iterable[T]](v: Expr[C]) extends Expr[Iterable[T]]
  case Seq[T](elements: Expr[T]*) extends Expr[scala.Seq[T]]
  case Const(value: T)

trait Fold[E]:
  def apply[Acc](acc: Acc, expr: E, f: [t] => (Acc, Expr[t]) => Acc): Acc

object Fold:
  private inline def summonAll[Elems <: Tuple]: List[Fold[?]] =
    inline erasedValue[Elems] match
      case _: (h *: tail) => summonInline[Fold[h]] :: summonAll[tail]
      case _: EmptyTuple => Nil

  final class Leaf[E] extends Fold[E]:
    def apply[Acc](acc: Acc, expr: E, f: [t] => (Acc, Expr[t]) => Acc): Acc = acc

  given [T: Fold as fold] => Fold[Seq[T]] = new Fold[Seq[T]] {
    def apply[Acc](acc: Acc, expr: Seq[T], f: [t] => (Acc, Expr[t]) => Acc): Acc =
      expr.foldLeft(acc)((a, e) => fold(a, e, f))
  }

  given Fold[EmptyTuple] = new Fold[EmptyTuple]:
    def apply[Acc](acc: Acc, expr: EmptyTuple, f: [t] => (Acc, Expr[t]) => Acc): Acc = acc

  given [H: Fold as h, T <: Tuple: Fold as t] => Fold[H *: T] =
    new Fold[H *: T]:
      def apply[Acc](acc: Acc, expr: H *: T, f: [t] => (Acc, Expr[t]) => Acc): Acc =
        val acc1 = h(acc, expr.head, f)
        t(acc1, expr.tail, f)

  private def product[E](m: Mirror.ProductOf[E], tupleFold: Fold[m.MirroredElemTypes]): Fold[E] =
    new Fold[E]:
      def apply[Acc](acc: Acc, expr: E, f: [t] => (Acc, Expr[t]) => Acc): Acc =
        tupleFold(acc, Tuple.fromProduct(expr.asInstanceOf[Product]).asInstanceOf[m.MirroredElemTypes], f)

  private def sum[E](m: Mirror.SumOf[E], cases0: () => List[Fold[?]]): Fold[E] =
    new Fold[E]:
      lazy val cases = cases0()
      def apply[Acc](acc: Acc, expr: E, f: [t] => (Acc, Expr[t]) => Acc): Acc =
        val ord = m.ordinal(expr)
        val caseFold = cases.apply(ord)
        caseFold.apply(acc, expr.asInstanceOf, f)

  inline given derived[E](using m: Mirror.Of[E]): Fold[E] =
    inline m match
      case m: Mirror.SumOf[E] => sum(m, () => summonAll[m.MirroredElemTypes])
      case m: Mirror.ProductOf[E] => product[E](m, summonInline[Fold[m.MirroredElemTypes]])

  given [T] => Fold[Expr.Const[T]] = Leaf()
  given Fold[Expr.UpcastToIterable[Any, Iterable[Any]]] = derived
  given [T] => Fold[Expr[T]] = new Fold[Expr[T]]:
    val default = derived[Expr[T]]
    def apply[Acc](acc: Acc, expr: Expr[T], f: [t] => (Acc, Expr[t]) => Acc): Acc =
      default(f(acc, expr), expr, f)
"#;
    check(&[], &[program]);
}

#[test]
fn implicit_scope_of_a_reduced_match_type() {
    let reduced = "trait ThingWithPart { type Part }\ntype PartField[A] = ThingWithPart { type Part = A }\n\
                   type ExtractPart[B] = B match { case PartField[a] => a }\ntrait TC[C]\nobject TC:\n  \
                   def tcForOptionPart[D](implicit tc: TC[ExtractPart[D]]): TC[Option[ExtractPart[D]]] = new {}\n\
                   class Value\nobject Value:\n  implicit val tcValue: TC[Value] = new {}\n\
                   class ValuePartHolder extends ThingWithPart { type Part = Value }\n\
                   class Test:\n  def t1: Unit =\n    val tc = TC.tcForOptionPart[ValuePartHolder]\n";
    check(&[], &[reduced]);
}

#[test]
fn compiletime_ops_of_floats_doubles_and_strings_fold() {
    let double = "import scala.compiletime.ops.double.*\nobject Test {\n  summon[2.0 + 3.0 =:= 6.0 - 1.0]\n  \
                  summon[1763.0 =:= 41.0 * 43.0]\n}\n";
    let float = "import scala.compiletime.ops.float.*\nobject Test {\n  summon[2.0f + 3.0f =:= 6.0f - 1.0f]\n  \
                 summon[1.0f + Float <:< Float]\n  summon[ToDouble[2.0f] =:= 2.0]\n}\n";
    let string = "import scala.compiletime.ops.string.*\nobject Test {\n  summon[Length[\"ab\"] =:= 2]\n  \
                  summon[CharAt[\"ab\", 1] =:= 'b']\n  summon[Substring[\"abc\", 1, 3] =:= \"bc\"]\n  \
                  summon[\"a\" + \"b\" =:= \"ab\"]\n}\n";
    check(&[], &[double, float, string]);
}

#[test]
fn mirror_of_a_tuple_class_and_a_generic_tuple() {
    let both = "import scala.deriving.*\nobject Test:\n  \
                val b = summon[Mirror.Product { type MirroredType = (Int, String) & (Int *: String *: EmptyTuple) }]\n";
    check(&[], &[both]);
}

#[test]
fn tracked_members_keep_their_singleton_types() {
    let overriding = "import scala.language.experimental.modularity\nimport scala.language.future\n\
                      trait F:\n  tracked val a: Int\nobject Test:\n  val f = new F:\n    val a = 1\n  \
                      summon[f.a.type <:< 1]\n";
    let inferred = "import scala.language.experimental.modularity\ntrait T:\n  type Self\n  type X\n\
                    class E(val we: Int is T)\ndef Test =\n  given w: Int is T:\n    type X = Long\n  \
                    val e = new E(w)\n  summon[e.we.X =:= Long]\n";
    check(&[], &[overriding, inferred]);
}

#[test]
fn candidates_whose_result_depends_on_their_implicit_parameters_fit() {
    let dependent = "import scala.deriving.Mirror\ncase class Person(id: Int)\n\
                     type Zip[T1 <: Tuple, T2 <: Tuple] <: Tuple = (T1, T2) match {\n  \
                     case (h1 *: t1, h2 *: t2) => (h1, h2) *: Zip[t1, t2]\n  case _ => Tuple\n}\n\
                     trait LG[A] { type Repr }\nobject LG {\n  type Aux[A, R] = LG[A] { type Repr = R }\n  \
                     transparent inline given inst[A <: Product](using m: Mirror.ProductOf[A]): \
                     Aux[A, Zip[m.MirroredElemLabels, m.MirroredElemTypes]] =\n    \
                     new LG[A] { type Repr = Tuple & Zip[m.MirroredElemLabels, m.MirroredElemTypes] }\n}\n\
                     object Test {\n  def f[A, R](a: A)(using LG.Aux[A, R]): R = ???\n  val x = f(Person(1))\n}\n";
    check(&[], &[dependent]);
}

#[test]
fn implicit_searches_dotty_decides_otherwise_are_refused() {
    let precise = "import scala.language.experimental.modularity\nobject Test:\n  \
                   def f[T](x: T)(using Precise { type Self = T }): T = x\n  val x = f(1)\n";
    let deepened = "trait Semigroup[T] {\n  extension (lhs: Int) def appendS(rhs: T): T = ???\n}\n\
                    object Semigroup {\n  implicit def sumSemigroup[N](implicit N: Numeric[N]): Semigroup[N] = ???\n}\n\
                    object Main {\n  import Semigroup.sumSemigroup\n  def f1 = 1 appendS 2\n}\n";
    let cases = [
        (precise, "Singleton or Precise witness"),
        (deepened, "ambiguous implicit argument of an extension container"),
    ];
    for (text, refusal) in cases {
        let Some(typed) = typed_by(text, Units::default()) else { return };
        let Err(Fallback::Unsupported { what, .. }) = typed else { panic!("not refused: {text}") };
        assert_eq!(what, refusal, "{text}");
    }
}

/// A comparison or type argument of a type whose argument was reported as an error has no error of
/// its own.
#[test]
fn types_of_a_reported_error_have_no_further_error() {
    let text = "trait H[F[_]]\ntrait K[F[_]]\nclass Of[F[_], A]\nobject Test {\n  val h: H[Int] = ???\n  \
                h == \"A\"\n  \"A\" == h\n  val k: K[Of[List, Missing]] = ???\n  \
                def d(x: H[String] | Int): Int = x\n}\n";
    let Some(Err(Fallback::Errors(diags))) = typed_unit(text, Units::errors_first()) else {
        assert!(typed_unit(text, Units::errors_first()).is_none(), "no errors: {text}");
        return;
    };
    let shown: Vec<&str> = diags.unique().iter().map(|d| d.message.as_str()).collect();
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown[0].starts_with("Type argument Int does not have the same kind"), "{shown:?}");
    assert!(shown[1].starts_with("Not found: type Missing"), "{shown:?}");
    assert!(shown[2].starts_with("Type argument String does not have the same kind"), "{shown:?}");
}

/// A match type applied to a type of a reported error is no refusal, which would hide the error.
#[test]
fn match_types_of_a_reported_error_are_erroneous() {
    let text = "trait H[F[_]]\ntype M[X] = X match { case H[f] => Int; case _ => String }\n\
                object Test {\n  val x: M[H[Int]] = 1\n}\n";
    let Some(typed) = typed_unit(text, Units::default()) else { return };
    let Err(Fallback::Errors(diags)) = typed else { panic!("no errors: {text}") };
    let shown: Vec<&str> = diags.unique().iter().map(|d| d.message.as_str()).collect();
    assert!(matches!(shown[..], [d] if d.starts_with("Type argument Int does not have")), "{shown:?}");
}

/// A search past `-Ximplicit-search-limit` warns and fails; where another given, a `NotGiven`,
/// `summonFrom`, a default argument or `typeChecks` leaves no error, the program is refused. An
/// ambiguity found before stays one.
#[test]
fn implicit_searches_past_the_limit_warn_and_fail() {
    let program = |other: &str| {
        format!(
            "//> using options -Ximplicit-search-limit:2\nclass A; class B; class C; class R\nobject Test {{\n  \
             implicit def c(implicit a: A, b: B): C = ???\n  implicit def a: A = ???\n  \
             implicit def b: B = ???\n  implicit def r(implicit c: C): R = ???\n  {other}\n  \
             val x = implicitly[R]\n}}\n"
        )
    };
    let too_large = "Implicit search problem too large.\n\
                     an implicit search was terminated with failure after trying 2 expressions.\n\
                     The root candidate for the search was:\n\n  method r in object Test  for  R}\n\n";

    let limited = "//> using options -Ximplicit-search-limit:2\nclass A; class B; class C; class R\n\
                   given a: A = A()\ngiven b: B = B()\ngiven c(using A, B): C = C()\ngiven r(using C): R = R()\n";
    let healed = program("implicit def r1(implicit a: A, b: B): R = ???");
    let not_given = format!("{limited}val x = summon[scala.util.NotGiven[R]]\n");
    let summon_from = format!(
        "{limited}inline def f = compiletime.summonFrom {{ case r: R => 1; case _ => 2 }}\nval x = f\n"
    );
    let default = format!("{limited}def f(using r: R = null) = r\nval x = f\n");
    let checked = format!("{limited}val x = compiletime.testing.typeChecks(\"summon[R]\")\n");
    let nested_not_given =
        "//> using options -Ximplicit-search-limit:3\nclass A; class B; class R; class X\n\
                            given a: A = A()\ngiven b: B = B()\n\
                            given r(using scala.util.NotGiven[X], A, B): R = R()\n\
                            def f(using n: scala.util.NotGiven[R] = null) = n\nval x = f\n"
            .to_owned();
    for text in [healed, not_given, summon_from, default, checked, nested_not_given] {
        let Some(typed) = typed_unit(&text, Units::default()) else { return };
        let Err(Fallback::Unsupported { what, .. }) = typed else { panic!("not refused: {text}") };
        assert_eq!(what, "implicit search over -Ximplicit-search-limit", "{text}");
    }

    let ambiguous = "//> using options -Ximplicit-search-limit:4\nclass A; class R; class S\n\
                     trait Low { given r1: R = R(); given r2: R = R() }\n\
                     object High extends Low { given r3(using A, A, A): R = R() }\nimport High.given\n\
                     given a: A = A()\ngiven s(using R): S = S()\nval x = summon[S]\n";
    let Some(Err(Fallback::Errors(diags))) = typed_unit(ambiguous, Units::errors_first()) else {
        panic!("no errors: {ambiguous}")
    };
    let shown = diags.unique();
    assert!(shown.iter().any(|d| d.message.starts_with("No best given instance of type S")), "{shown:?}");

    let failing = program("");
    let Some(Err(Fallback::Errors(diags))) = typed_unit(&failing, Units::errors_first()) else {
        panic!("no errors: {failing}")
    };
    let shown: Vec<&str> = diags.unique().iter().map(|d| d.message.as_str()).collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].starts_with(too_large) && shown[1].starts_with("No given instance of type R"));
}

/// A candidate whose result depends on its implicit parameters and whose applied result misfits
/// a goal without type variables is discarded, as tapir's `join` for `concatSingleAndSingle` of
/// an output chain with a declared type, also where the candidate fixes a type variable of the
/// goal; one that fits is chosen over two lower-priority candidates (#827).
#[test]
fn dependent_candidates_misfitting_a_determined_goal_are_discarded() {
    let concat = "trait AppendOne[P, S] { type Out }\nobject AppendOne {\n  \
                  implicit def append1[T1, L]: AppendOne[Tuple1[T1], L] { type Out = (T1, L) } = ???\n  \
                  implicit def append2[T1, T2, L]: AppendOne[(T1, T2), L] { type Out = (T1, T2, L) } = ???\n}\n\
                  trait Case[A, B, Op] { type Out }\nobject Fold {\n  implicit def step[T, A](implicit a: \
                  AppendOne[T, A]): Case[T, A, Fold.type] { type Out = a.Out } = ???\n}\n\
                  trait FoldLeft[In, T, Op] { type Out }\nobject FoldLeft {\n  implicit def t1[In, A, Op]\
                  (implicit f: Case[In, A, Op]): FoldLeft[In, Tuple1[A], Op] { type Out = f.Out } = ???\n}\n\
                  trait Join[P, S] { type Out }\nobject Join {\n  implicit def join[P, S](implicit fold: \
                  FoldLeft[P, S, Fold.type]): Join[P, S] { type Out = fold.Out } = ???\n}\n\
                  trait TupleArity[T]\nobject TupleArity {\n  implicit def any[A]: TupleArity[A] = ???\n}\n\
                  trait ParamConcat[T, U] { type Out }\nobject ParamConcat extends Low1\n\
                  trait Low1 extends Low0 {\n  implicit def singleAndTuple[T, U, TU](implicit tc: \
                  Join[Tuple1[T], U] { type Out = TU }): ParamConcat[T, U] { type Out = TU } = ???\n  \
                  implicit def tupleAndSingle[T, U, TU](implicit tc: Join[T, Tuple1[U]] { type Out = TU }, \
                  ta: TupleArity[T]): ParamConcat[T, U] { type Out = TU } = ???\n}\n\
                  trait Low0 {\n  implicit def singleAndSingle[T, U, TU](implicit tc: \
                  Join[Tuple1[T], Tuple1[U]] { type Out = TU }): ParamConcat[T, U] { type Out = TU } = ???\n}\n\
                  class Out[T] {\n  def and[J, IJ](o: Out[J])(implicit c: ParamConcat[T, J] { type Out = IJ }): \
                  Out[IJ] = ???\n}\n\
                  def run: Out[(Int, Long, String)] = Out[Int]().and(Out[Long]()).and(Out[String]())\n";
    let generic = "trait Key { type V }\nobject IntKey extends Key { type V = Int }\n\
               trait Helper[A] { type Out }\nobject Helper { implicit val hi: Helper[Int] { type Out = String } = ??? }\n\
               trait Gen[A] { type Repr }\nobject Gen extends LowGen {\n  \
               type Aux[A, R] = Gen[A] { type Repr = R }\n  \
               implicit def dep[A](implicit h: Helper[A]): Aux[A, h.Out] = ???\n  \
               implicit def sel[A](implicit key: IntKey.type): Gen[A] { type Repr = key.V | String } = ???\n}\n\
               trait LowGen {\n  implicit def lo1[A, R]: Gen.Aux[A, R] = ???\n  \
               implicit def lo2[A, R]: Gen.Aux[A, R] = ???\n}\n\
               implicit val ik: IntKey.type = IntKey\n";
    let chosen = format!(
        "{generic}val a = implicitly[Gen.Aux[Int, String]]\nval b = implicitly[Gen[Int] {{ type Repr <: AnyRef }}]\n\
         val c = implicitly[Gen[Long] {{ type Repr = String | Int }}]\nval d = implicitly[Gen[Long] {{ type Repr >: Int }}]\n"
    );
    let fallen = format!("{generic}val e = implicitly[Gen.Aux[Int, Long]]\n");
    let fixed = "trait Helper[A] { type Out }\nobject Helper { implicit val hi: Helper[Int] { type Out = String } = ??? }\n\
                 trait Gen[A] { type Repr; type Y }\nobject Gen extends LowGen {\n  \
                 implicit def dep[A](implicit h: Helper[A]): Gen[A] { type Repr = h.Out; type Y = Long } = ???\n}\n\
                 trait LowGen { implicit def lo[A, R, Z]: Gen[A] { type Repr = R; type Y = Z } = ??? }\n\
                 def f[R](u: Unit)(implicit g: Gen[Int] { type Repr = R; type Y = R }): Unit = ()\n\
                 val a = implicitly[Gen[Int] { type Repr = Long; type Y = Long }]\n\
                 val b = implicitly[Gen[Int] { type Repr <: AnyVal }]\nval c = f(())\n";
    check(&[(&fallen, "Ambiguous given instances")], &[concat, &chosen, fixed]);
}

/// A selection of a private or missing member calls the one extension method in scope that takes
/// the qualifier, also where its argument does not fit (E007), and does not convert the
/// qualifier to a class whose member it fits (#776, #777); a qualifier the extension method does
/// not take, also by name, a `using` clause before the receiver without an argument, an expected
/// function type the call does not conform to, or several extension methods none of which fits,
/// convert it.
#[test]
fn extensions_taking_the_qualifier_are_called_before_conversions() {
    let prelude = |member: &str, extensions: &str| {
        format!(
            "import scala.language.implicitConversions\nclass D\nclass C({member})\nobject C:\n  \
             given Conversion[C, Wrap] = c => Wrap(\"conv\")\nclass Wrap(s: String):\n  \
             def name(n: Int): String = s\n{extensions}"
        )
    };
    let (private, single) =
        ("private val name: String", "extension (c: C) def name(s: String): String = \"s\"\n");
    let call = "def run = C(\"x\").name(1)\n";
    for text in [prelude(private, single) + call, prelude("", single) + "def run = C().name(1)\n"] {
        let Some(typed) = typed(&text) else { return };
        let Err(Fallback::Errors(diags)) = typed else { panic!("not rejected: {text}") };
        let at = text.rfind("(1)").map(|i| i as u32 + 1);
        let errors: Vec<_> = diags.unique().iter().map(|d| (d.id.map(|i| i.code as u32), d.offset)).collect();
        assert_eq!(errors, [(Some(7), at)], "{text}");
    }
    let other = "extension (c: D) def name(s: String): String = \"s\"\n";
    let overloaded = "object Exts:\n  extension (c: C) def name(s: String): String = \"s\"\n  \
                      extension (c: C) def name(b: Boolean): String = \"b\"\nimport Exts.*\n";
    check(
        &[],
        &[
            &(prelude(private, single) + "def run = C(\"x\").name(\"a\")\n"),
            &(prelude(private, other) + call),
            &(prelude(private, other) + "val f: Int => String = C(\"x\").name\n"),
            &(prelude(private, overloaded) + call),
            &(prelude(private, single) + "val f: Int => String = C(\"x\").name\n"),
            &(prelude("", single) + "val f: Int => String = C().name\n"),
            &(prelude(private, "extension (using x: Long)(c: C) def name(s: String): String = \"s\"\n")
                + call),
            &(prelude(private, "extension (c: => D) def name(s: String): String = \"s\"\n") + call),
        ],
    );
}

#[test]
fn overloaded_extension_unapply_beside_unapply_seq_is_refused() {
    let both = "object Both { def unapplySeq(x: Int): Option[Seq[Int]] = Some(Seq(-1)) }\n";
    let test = "def f(x: Int): Int = x match { case Both(a) => a }\n";
    check(
        &[(
            &(both.to_owned()
                + "extension (b: Both.type)\n  def unapply(x: Int): Option[Int] = Some(x)\n  \
                   def unapply(x: String): Option[Int] = Some(x.length)\n"
                + test),
            "unsupported extension unapply beside unapplySeq",
        )],
        &[&(both.to_owned()
            + "object Other\nextension (b: Both.type) def unapply(x: Int): Option[Int] = Some(x)\n\
               extension (o: Other.type) def unapply(x: Int): Option[Int] = Some(x)\n"
            + test)],
    );
}

/// A companion object that becomes its class's mirror keeps a `fromProduct` or `ordinal` it has
/// or inherits, which must override the mirror's with a compatible type (#807).
#[test]
fn companion_mirror_methods_override_the_mirrors() {
    let incompatible = "has incompatible type";
    check(
        &[
            (
                "trait B[T] { def fromProduct(p: T): Any = \"B\" }\ncase class C(a: Int)\nobject C extends B[Product]\n",
                incompatible,
            ),
            ("case class C(a: Int)\nobject C { def fromProduct(p: Product): Any = \"x\" }\n", incompatible),
            (
                "trait B[T] { def ordinal(x: T): Long = 9 }\nsealed trait K\nobject K extends B[K]\n\
                 case class K1() extends K\n",
                incompatible,
            ),
            (
                "sealed trait K\nobject K { def ordinal(x: K): String = \"s\" }\ncase class K1() extends K\n",
                incompatible,
            ),
            (
                "trait B[T] { def fromProduct(p: T): Any = \"B\" }\n\
                 def f = { case class C(a: Int); object C extends B[Product]; C(1) }\n",
                incompatible,
            ),
            ("case class C[T](a: T)\nobject C { def fromProduct(p: Product): Any = 1 }\n", incompatible),
            (
                "sealed trait K[T]\nobject K { def ordinal(x: K[?]): String = \"g\" }\n\
                 case class K1() extends K[Int]\n",
                incompatible,
            ),
            (
                "case class C(a: Int)\nobject C { def fromProduct(p: Product { def productArity: Int }): Any = 1 }\n",
                incompatible,
            ),
        ],
        &[
            "case class C(a: Int)\nobject C { def fromProduct(p: Product): C = C(7) }\n",
            "trait B[T] { def ordinal(x: T): Int = 9 }\nsealed trait K\nobject K extends B[K]\n\
             case class K1() extends K\n",
            "trait B { def fromProduct(p: Any): Any = 1 }\ncase class C(a: Int)\nobject C extends B\n",
            "sealed trait K\nobject K { def ordinal(x: K): String = \"s\" }\ncase class K1() extends K\nclass K2 extends K\n",
            "case class C[T](a: T)\nobject C { def fromProduct(p: Product): C[Int] = C(1) }\n",
            "case class C[A, B](a: A, b: B)\nobject C { def fromProduct(p: Product): C[Any, Any] = C(1, 2) }\n",
            "trait B[X] { def fromProduct(p: Product): X = ??? }\ncase class C[T](a: T)\nobject C extends B[C[String]]\n",
            "case class C[T](a: T)\nobject C { def fromProduct[U](p: Product): String = \"poly\" }\n",
            "case class C(a: Int)\nobject C { type MirroredMonoType = Any; def fromProduct(p: Product): Any = 1 }\n",
            "sealed trait K[T]\nobject K { def ordinal(x: K[Int]): String = \"gi\" }\ncase class K1() extends K[Int]\n",
            "trait Foo\nclass Bar extends Foo\nsealed trait K[T <: Foo]\nobject K { def ordinal(x: K[? <: Foo]): Int = 7 }\n\
             case class K1() extends K[Bar]\n",
        ],
    );
}

/// The `fromProduct` or `ordinal` a companion object inherits from its mirror class clashes
/// with a method it has or inherits of the same erased signature that does not match it (#808).
#[test]
fn companion_mirror_methods_clash_after_erasure() {
    let inherited = "Name clash between inherited members";
    let defined = "Name clash between defined and inherited member";
    let sum = |o: &str| format!("sealed trait K\n{o}\ncase class K1() extends K\n");
    let (any, any_ref) = (
        sum("trait O { def ordinal(x: Any): Int = 3 }\nobject K extends O"),
        sum("trait O { def ordinal(x: AnyRef): Int = 3 }\nobject K extends O"),
    );
    let poly = sum("trait O { def ordinal[T](x: T): Int = 3 }\nobject K extends O");
    let own = sum("object K { def ordinal(x: Any): Int = 3 }");
    let product = "trait B[P <: Product] { def fromProduct(p: P): Any = 1 }\ncase class C(a: Int)\n\
                   object C extends B[Product & Serializable]\n";
    let overloads = sum(
        "trait O { def ordinal(x: String): Int = 3; def ordinal(x: Any, y: Int): Int = 4 }\nobject K extends O",
    );
    check(
        &[
            (&any, inherited),
            (&any_ref, inherited),
            (&poly, inherited),
            (&own, defined),
            (product, inherited),
        ],
        &[
            &overloads,
            "trait B { def fromProduct(p: Any): Any = 1 }\ncase class C(a: Int)\nobject C extends B\n",
            "case class C[T](a: T)\nobject C { def fromProduct[U <: Product](p: U): String = \"poly\" }\n",
            "sealed trait K[T]\nobject K { def ordinal(x: K[Int]): String = \"gi\"; def ordinal(x: Any, y: Int): Int = 3 }\n\
             case class K1() extends K[Int]\n",
        ],
    );
}

/// A method whose right-hand side is a context function has its parameters as its own in the class
/// file, where it clashes with a method that has them (#1570), as dotty's `ElimErasedValueType`,
/// `Erasure` and `Bridges` report; one without right-hand side returns the function.
#[test]
fn context_results_clash_after_erasure() {
    let defined = "Name clash between defined and inherited member";
    let inherited = "Name clash between inherited members";
    let conflict = "Conflicting definitions";
    let a = |rest: &str| format!("trait A {{ def a: Int ?=> Int = 7 }}\n{rest}\n");
    let throws = |rest: &str| {
        format!(
            "import language.experimental.saferExceptions\nimport annotation.targetName\nclass E extends Exception\n{rest}\n"
        )
    };
    let value = "class V(val n: Object) extends AnyVal\ntrait P[T] { def a(x: T): Int ?=> Int";
    let both = "trait A { def a(x: List[Int]): Int throws E = 1 }\ntrait B { def a(x: List[String])";
    let rejected = [
        (a("class D extends A { def a(x: Int): Int = 9 }"), "def a(x: Int): Int in class D at line 2\nhave the same type (x: Int): Int after erasure."),
        (a("class D extends A { def a(using x: Int): Int = 9 }"), defined),
        (a("trait B { def a(x: Int): Int = 9 }\nclass D extends A, B"), inherited),
        (a("class D extends A { @annotation.targetName(\"a\") def b(x: Int): Int = 9 }"), "have the same name and type (x: Int): Int"),
        (a("trait B { def a(x: Int): Int }\nabstract class D extends B { export A2.a }\nobject A2 extends A"), "have the same type (using x$0: Int): Int"),
        ("class D extends A { def a(x: Int): Int = 9 }\ntrait A { def a: Int ?=> Int = 7 }\n".into(), defined),
        ("class D { def a: Int ?=> Int = 7; def a(x: Int): Int = 9 }\n".into(), conflict),
        ("class D { def a(x: Int): String ?=> Int = 7; def a(x: Int, y: String): Int = 9 }\n".into(), conflict),
        ("trait A[T] { def a: T ?=> Int = 7 }\nclass D extends A[Int] { def a(x: Any): Int = 9 }\n".into(), defined),
        ("sealed trait K\ncase class L() extends K\ntrait O { def ordinal: Any ?=> Int = 3 }\nobject K extends O\n".into(), inherited),
        (format!("{value} = 3 }}\nclass D extends P[V] {{ override def a(x: V): Int ?=> Int = 7 }}\n"), "bridge generated for member method a"),
        (throws("class A { def a: Int throws E = 7 }\nclass D extends A { @targetName(\"a\") def b: Int = 9 }"), "have the same name and type (): Int after erasure."),
        (throws(&format!("{both}: Int throws E = 2 }}\nclass C extends A, B")), inherited),
        ("trait A { def o(x: List[Int]): Int = 1 }\ntrait B { def o(x: List[String]): Int = 2 }\nclass C extends A with B\n".into(), "have the same type (x: List): Int after erasure."),
    ];
    let accepted = [
        "trait A { def a: Int ?=> Int }\nabstract class D extends A { def a(x: Int): Int = 9 }\n".into(),
        a("class D extends A { override def a: Int ?=> Int = 9; def a(x: Long): Int ?=> Int = 1; def b(x: Int): Int = 1 }"),
        a("class D extends A { @annotation.targetName(\"b\") def a(x: Int): Int = 9 }"),
        a("val e = compiletime.testing.typeChecks(\"class D extends A { def a(x: Int): Int = 9 }\")"),
        "trait A { val a: Int ?=> Int = 7 }\nclass D extends A { def a(x: Int): Int = 9 }\n".into(),
        "trait A { private def a: Int ?=> Int = 7 }\nclass D extends A { def a(x: Int): Int = 9 }\n".into(),
        "trait A { def a(x: List[Int]): Int ?=> Int = 1 }\ntrait B { def a(x: List[String]): String ?=> Int = 2 }\nclass C extends A, B\n".into(),
        format!("{value} }}\nclass D extends P[V] {{ def a(x: V): Int ?=> Int = 7 }}\n"),
        throws("trait A { def a: Int throws E = 7 }\nclass D extends A { @targetName(\"a\") def b: Int = 9 }"),
        throws(&format!("{both}: String throws E = \"\" }}\nclass C extends A, B")),
    ];
    let arrays = "class D { def a(x: Array[V]): Int ?=> Int = 1; def a(x: Array[Object]): Int ?=> Int = 2 }";
    let checked = "class V(val n: Object) extends AnyVal\nval e: false = compiletime.testing.typeChecks";
    let checked = format!("{checked}(\"{arrays}\")\n");
    let rejected: Vec<(&str, &str)> = rejected.iter().map(|(code, error)| (code.as_str(), *error)).collect();
    let accepted: Vec<&str> = accepted.iter().chain([&checked]).map(String::as_str).collect();
    check(&rejected, &accepted);
    let clash = a("class D extends A { def a(x: Int): Int = 9 }");
    let conflicting = "trait A { def o(x: List[Int]): Int = 1 }\ntrait B { def o(x: List[String]): Int = 2 }\nclass C extends A with B\n";
    check_first_errors(&[(&clash, Some(120), "D extends"), (conflicting, Some(120), "C extends")]);
}

/// A class inheriting overloaded methods of which two have default arguments, whose default getters
/// would override each other, is refused as dotty's `checkOverloadedRestrictions` does.
#[test]
fn inherited_overloads_with_defaults_are_refused() {
    let both = |second: &str, class: &str| {
        format!("trait A {{ def o(x: List[Int] = List(1)): Int = x.sum }}\ntrait B {{ {second} }}\n{class}\n")
    };
    let strings = "def o(x: List[String] = List(\"b\")): String = x.mkString";
    let class = "class C extends A, B";
    let error = |class: &str| {
        format!(
            "in {class}, multiple overloaded alternatives of method o define default arguments.\nThe members with defaults are defined in trait B and trait A."
        )
    };
    let rejected = [
        (both(strings, class), error("class C")),
        (both("def o(x: String = \"b\"): String = x", "trait C extends A, B"), error("trait C")),
        (both("def o(x: List[String])(y: Int = 2): String = \"\"", class), error("class C")),
    ];
    let accepted = [
        both("def o(x: List[String]): String = x.mkString", class),
        both(
            "def o(x: String): Int = 2",
            "trait D extends A { override def o(x: List[Int] = Nil): Int = 2 }\nclass C extends A, B, D",
        ),
        "class A(x: Int = 1)\nclass C(y: String = \"\") extends A(2)\n".into(),
    ];
    let rejected: Vec<_> = rejected.iter().map(|(code, error)| (code.as_str(), error.as_str())).collect();
    let accepted: Vec<_> = accepted.iter().map(String::as_str).collect();
    check(&rejected, &accepted);
}

/// An enum companion's own `ordinal(x: E)` of another result type is an incompatible override of
/// its mirror's (#811); a generic sealed class's companion's `ordinal(x: K[Int]): Int` clashes
/// with its mirror's after erasure (#812).
#[test]
fn enum_and_generic_companion_ordinals() {
    check(
        &[
            (
                "enum E { case A, B }\nobject E { def ordinal(x: E): String = \"s\" }\n",
                "has incompatible type",
            ),
            (
                "sealed trait K[T]\nobject K { def ordinal(x: K[Int]): Int = 9 }\n\
                 case class K1() extends K[Int]\ncase class K2() extends K[Int]\n",
                "Name clash between defined and inherited member",
            ),
        ],
        &[
            "enum E { case A, B }\nobject E { def ordinal(x: E): Int = 5 }\n",
            "enum E { case A, B }\nobject E { def ordinal(x: Int): String = \"i\" }\n",
        ],
    );
}

/// Definition checks report dotty's error with its code at the member, or at the class name for
/// unimplemented members, instead of refusing the class (#764).
#[test]
fn definition_check_errors_are_at_the_member_with_dottys_code() {
    check_first_errors(&[
        ("class C {\n  def apply: C\n}\nobject T {\n  (new C)(22)\n}\n", Some(50), "(22)"),
        ("trait A { def f: Int }\nclass B extends A\n", Some(231), "B extends"),
        ("enum E { case X; def f: Int }\n", Some(231), "X;"),
        ("class A { def f = 1 }\nclass B extends A { def f = 2 }\n", Some(164), "f = 2"),
        (
            "class A { def y: Int = 1 }\nclass B extends A { override def y: String = \"\" }\n",
            Some(164),
            "y: String",
        ),
        ("class A\nclass B extends A { override def g = 1 }\n", Some(37), "g = 1"),
        (
            "class A { def g(x: Int) = 1 }\nclass B extends A { override def g(x: String) = 1 }\n",
            Some(38),
            "g(x: String",
        ),
        ("class C { val x = 1; val x = 2 }\n", Some(120), "x = 2"),
        (
            "object O {\n  def r(a: Int, b: Int = 0) = a\n  def r(a: String, b: Int = 0) = a\n}\n",
            None,
            "r(a: String",
        ),
        ("object O\nobject O\n", Some(161), "O"),
    ]);
}

/// Checks the code of the first error of each program and that it is on the line of the last
/// occurrence of the given text.
fn check_first_errors(cases: &[(&str, Option<u16>, &str)]) {
    if universe().is_none() {
        return;
    }
    for &(text, code, at) in cases {
        let d = match typed(text) {
            Some(Err(Fallback::Errors(d))) => d,
            Some(Err(Fallback::Unsupported { what, .. })) => panic!("refused: {what}\n{text}"),
            _ => panic!("no errors for {text}"),
        };
        let first = d.unique()[0];
        assert_eq!(first.id.map(|id| id.code.number()), code, "{text}: {}", first.message);
        let line = |offset: usize| text[..offset].matches('\n').count();
        let expected = text.rfind(at).expect("the member");
        let got = first.offset.expect("a position") as usize;
        assert_eq!(line(got), line(expected), "{text}: {}", first.message);
    }
}

/// The type of a block that applies an alias to a type member of a local value takes no list of
/// another element type, where dotty's `Cell[List[?]]` does (docs/upstream-bugs.md, 67).
#[test]
fn a_block_s_aliased_invariant_type_stays_sound() {
    let program = |arg: &str| {
        format!(
            "class Cell[A](var a: A)\nobject O {{\n  type Lam[X] = Cell[List[X]]\n  \
             trait Holder {{ type H; def lam: Lam[H] }}\n  def h: Holder = ???\n  \
             val a = {{ val x: Holder = h; x.lam }}\n  def f(c: {arg}): Any = ???\n  val r = f(a)\n}}\n"
        )
    };
    let error = "Found:    (O.a : Cell[? >: List[Nothing] <: List[Any]])\nRequired: Cell[List[?]]";
    check(&[(&program("Cell[List[?]]"), error)], &[&program("Cell[? <: List[Any]]")]);
}

/// Modifiers a definition may not have are errors at its name (#765).
#[test]
fn misplaced_modifiers_are_reported_at_the_definition() {
    check_first_errors(&[
        ("object O {\n  def f: Int\n}\n", Some(67), "f"),
        ("trait T {\n  private def f: Int\n}\n", Some(60), "f"),
        ("class C {\n  lazy def f = 1\n}\n", Some(156), "f"),
        ("class C {\n  lazy type X = Int\n}\n", None, "X"),
        ("class C {\n  abstract val f = 1\n}\n", Some(63), "f"),
        ("class A { def f = 1 }\nclass B extends A {\n  abstract override def f = 2\n}\n", Some(64), "f"),
        ("sealed trait S\nfinal trait T\n", Some(65), "T"),
        ("class A\nfinal sealed class C\n", None, "C"),
        ("class C(\n  inline x: Int)\n", Some(118), "x"),
        ("object O {\n  transparent def f = 1\n}\n", None, "f"),
        ("class C {\n  inline type T = Int\n}\n", Some(156), "T"),
        ("class C(\n  lazy val x: Int)\n", None, "x"),
    ]);
    check(
        &[],
        &[
            "open abstract class A { protected[this] def x: Int; private[this] val y = 1 }\n\
             final case class CC(private val x: Int, protected var y: Int, final val z: Int)\n\
             transparent trait TT\ntransparent abstract class TA\nprivate class P\n",
            "trait T { final def f = 1; private lazy val x = 1; sealed trait I; final class J; private[T] var v = 1 }\n\
             trait U extends T { abstract override def toString: String = super.toString }\n",
            "object O { inline val x = 1; inline def f(inline a: Int) = a; transparent inline def g = 1 }\n\
             object X { def m = { lazy val x = 1; final class Y; implicit val z: Int = 1; inline def i = 1; implicit class IC(x: Int) } }\n",
        ],
    );
}

/// Parents a class may not have are errors at the parent or class; the singleton type of a value
/// and an intersection are no class types (#765).
#[test]
fn illegal_parents_are_reported() {
    check_first_errors(&[
        ("trait T\nclass B extends T with T\n", None, "B"),
        ("final class A\nclass B extends A\n", Some(93), "B"),
        ("case class A(x: Int)\ncase class B(y: Int) extends A(y)\n", None, "B"),
        ("class A\nclass B\nclass C extends A with B\n", Some(104), "C"),
        ("enum E { case A }\nclass C(x: Int) extends E\n", Some(125), "C"),
        ("enum E { case A }\nobject C extends E\n", Some(125), "C"),
        ("object O {\n  val x = new Object\n  class X extends x.type\n}\n", Some(170), "X"),
        ("trait A\ntrait B\ntype C = A & B\nclass X extends C\n", Some(170), "X"),
    ]);
    check(
        &[],
        &[
            "class A; trait T; trait U extends T; class B extends A with T with U\n",
            "class A(x: Int); trait T extends A; class B extends A(1) with T\n",
            "trait T(x: Int); class B extends T(1); class C extends B with T\n",
            "class A; type B = A; class C extends B\n",
            "trait T; enum F extends T { case A }; class G extends T\n",
            "enum F { case A; case B(x: Int); case C extends F }\nobject O { val f = F.B(1) }\n",
        ],
    );
}

/// An override that changes the kind, the parameters' `inline` or the `@targetName` of a member is
/// an error at it; the setter of a `var` parameter implements a declared one (#765).
#[test]
fn incompatible_overrides_are_reported_at_the_member() {
    check_first_errors(&[
        ("class A { val x: Int = 1 }\nclass B extends A {\n  override lazy val x = 1\n}\n", Some(164), "x"),
        ("class A { lazy val x: Int = 1 }\nclass B extends A {\n  override val x = 1\n}\n", Some(164), "x"),
        ("trait A { val x: Int }\nclass B extends A {\n  def x: Int = 2\n}\n", Some(164), "x"),
        ("class A { var x: Int = 1 }\nclass B extends A {\n  override var x: Int = 2\n}\n", Some(164), "x"),
        ("trait A { inline def f: Int }\nclass B extends A {\n  def f: Int = 1\n}\n", Some(164), "f"),
        (
            "trait A { inline def f(x: Int): Int }\nclass B extends A {\n  inline def f(inline x: Int): Int = x\n}\n",
            None,
            "f",
        ),
        (
            "import scala.annotation.targetName\ntrait A { def f: Int }\nclass B extends A {\n  \
             @targetName(\"g\") def f: Int = 1\n}\n",
            Some(164),
            "f",
        ),
        (
            "object O { opaque type I = Int; trait T { def f: I } }\nclass C extends O.T {\n  def f: Int = 1\n}\n",
            Some(164),
            "f",
        ),
        ("class A { def x: Int = 1 }\nabstract class B extends A {\n  val x: Int\n}\n", Some(164), "B"),
        ("class A { var x = 1 }\nclass B extends A {\n  override def x = 2\n}\n", Some(164), "x"),
        ("trait A { def f: Int }\nclass B extends A {\n  def f(): Int = 1\n}\n", Some(164), "f"),
        (
            "class A { def f()(): Int = 1 }\nclass B extends A {\n  override def f: Int = 2\n}\n",
            Some(164),
            "f",
        ),
        (
            "trait A { def f(x: List[Int]) = 1 }\nclass B extends A {\n  def f(x: List[String]) = 2\n}\n",
            Some(120),
            "B",
        ),
        (
            "class A { def f(x: Int, y: Int) = 1 }\nclass B extends A {\n  def f(x: Int)(y: Int) = 2\n}\n",
            Some(120),
            "B",
        ),
        (
            "trait A { def f(x: List[Int]) = 1; def g = 1 }\nclass B extends A {\n  def f(x: List[String]) = 2\n  \
             def g = 2\n}\n",
            Some(164),
            "g = 2",
        ),
    ]);
    check(
        &[],
        &[
            "class A { def x: Any = 1 }\nclass B extends A { override object x }\ninline object O\n",
            "trait A { def x: Int }\nclass B extends A { var x: Int = 2 }\n",
            "class A { def x: Int = 1 }\nabstract class B extends A { def x: Int }\n",
            "trait A { def f(x: Int): Int }\nclass B extends A { inline def f(x: Int): Int = x }\n",
            "import scala.annotation.targetName\ntrait A { @targetName(\"gg\") def f(x: Int): Int = 1 }\n\
             class B extends A { @targetName(\"ff\") def f(x: String): Int = 1 }\n",
            "trait H { def id: String; def id_=(x: String): Unit }\nclass E(var id: String) extends H\n",
            "class M(val d: Double) extends AnyVal\ntrait A[T] { def f(x: T) = 1 }\n\
             class B extends A[M] { def f(x: Double) = 2 }\n",
        ],
    );
}

/// A member inherited from one parent that changes the kind of another parent's is an error at the
/// class (#765).
#[test]
fn incompatible_inherited_overrides_are_reported_at_the_class() {
    check_first_errors(&[
        ("trait A { val f: Int }\ntrait B { def f: Int = 1 }\nclass C extends B with A\n", Some(164), "C"),
        ("trait A { val f: Int }\ntrait B { var f: Int = 1 }\nclass C extends B with A\n", Some(164), "C"),
        (
            "trait A { val f: Int }\ntrait B { lazy val f: Int = 1 }\nclass C extends B with A\n",
            Some(164),
            "C",
        ),
        (
            "trait A { inline def f: Int }\ntrait B { def f: Int = 1 }\nclass C extends B with A\n",
            Some(164),
            "C",
        ),
        ("trait A { def f: Int }\ntrait B { def f(): Int = 1 }\nclass C extends B with A\n", Some(164), "C"),
    ]);
    check(
        &[],
        &[
            "trait A { def f: Int }\ntrait B { val f: Int = 1 }\nclass C extends B with A\n",
            "trait A { val f: Any }\ntrait B { object f }\nclass C extends B with A\n",
            "trait A { val f: Int }\nabstract class B { def f: Int }\ntrait C extends B with A\n",
        ],
    );
}

/// Exports with nothing to forward are errors at the selector, clashing forwarders at the later
/// one (#765).
#[test]
fn exports_of_no_eligible_member_are_reported_at_the_selector() {
    check_first_errors(&[
        ("class A\nclass B {\n  val a = new A\n  export a.f\n}\n", None, "f"),
        ("class A { private def f = 1 }\nclass B {\n  val a = new A\n  export a.f\n}\n", None, "f"),
        ("class A { def f = 1 }\nclass B extends A {\n  val a = new A\n  export a.f\n}\n", None, "f"),
        ("trait P { def foo: Int }\nclass A extends P {\n  export this.foo\n}\n", None, "foo"),
        ("trait P { def foo: Int }\nabstract class A { self: P =>\n  export self.foo\n}\n", None, "foo"),
        ("class A { def f = 1 }\nclass B {\n  var a = new A\n  export a.f\n}\n", Some(83), "a.f"),
        (
            "class A { def f = 1 }\nclass B {\n  val a = new A; val b = new A\n  export a.f\n  export b.f\n}\n",
            Some(120),
            "b.f",
        ),
    ]);
    check(
        &[],
        &[
            "class A { def f = 1; private def g = 2; override def toString = \"a\" }\n\
             class B { val a = new A; export a.* }\n",
            "class A { def f = 1; def g = 2 }\nclass B { val a = new A; export a.{f as h, g as _, *} }\n",
            "trait T { def f: Int }\nclass A extends T { def f = 1 }\nclass B extends T { val a = new A; export a.f }\n",
            "class A { def f(x: Int) = 1 }\nclass C { def f(x: String) = 1 }\n\
             class B { val a = new A; val c = new C; export a.f; export c.f }\n",
            "trait P { def foo: Int }\nclass G(p: P) { self: P => export p.foo }\n",
            "class B { val a = new java.util.ArrayList[Int]; export a.* }\n",
        ],
    );
}

/// A `@targetName` or `@unroll` dotty does not take is an error at its argument or definition
/// (#765).
#[test]
fn misplaced_target_names_and_unrolls_are_reported() {
    check_first_errors(&[
        (
            "import scala.annotation.targetName\nobject O {\n  @targetName(\"a\" + \"b\") def a = 1\n}\n",
            None,
            "def a",
        ),
        ("import scala.annotation.targetName\nobject O {\n  @targetName(\"\") def a = 1\n}\n", None, "def a"),
        (
            "import scala.annotation.targetName\nobject O {\n  @targetName(name = \"b\") def a = 1\n}\n",
            None,
            "def a",
        ),
        ("import scala.annotation.targetName\n@targetName(\"B\") class A\n", Some(169), "A"),
        (
            "import scala.annotation.targetName\nclass A(x: Int) {\n  @targetName(\"c\") def this() = this(1)\n}\n",
            None,
            "this()",
        ),
        (
            "//> using options -experimental\nimport scala.annotation.unroll\nobject A {\n  \
             def f(x: Int, @unroll y: Int) = x\n}\n",
            None,
            "y",
        ),
        (
            "//> using options -experimental\nimport scala.annotation.unroll\nobject A {\n  \
             def f(x: Int, @unroll y: Int = 0)(a: Int, @unroll b: Int = 0) = x\n}\n",
            None,
            "f",
        ),
        (
            "//> using options -experimental\nimport scala.annotation.unroll\nclass C {\n  @unroll val x = 1\n}\n",
            Some(207),
            "x",
        ),
        (
            "import scala.annotation.targetName\ntrait T { def y: Int; @targetName(\"b\") def y_=(x: Int): Unit }\n\
             class A extends T {\n  var y = 1\n}\n",
            Some(164),
            "y",
        ),
    ]);
    check(
        &[],
        &[
            "import scala.annotation.targetName\ntrait T { @targetName(\"b\") var y = 1; def b(x: Int): Unit = () }\n\
             trait U { @targetName(\"b\") def y: Int; def y_=(x: Int): Unit }\n\
             class A extends U { @targetName(\"b\") var y = 1 }\n",
            "import scala.annotation.targetName\nclass A { @targetName(\"plus\") def +(x: Int): Int = x }\n\
             object O { final val N = \"n\"; @targetName(\"foo\") def bar = 1 }\n",
            "//> using options -experimental\nimport scala.annotation.unroll\n\
             class A { final def f(x: Int, @unroll y: Int = 0) = x }\n\
             object B { def f(x: Int, @unroll y: Int = 0, @unroll z: Int = 1)(a: Int) = x }\n\
             case class E(x: Int, @unroll y: Int = 0)\n",
        ],
    );
}

/// A definition whose inferred type needs itself is an error at the reference (#765).
#[test]
fn recursive_definitions_without_a_type_are_reported_at_the_reference() {
    check_first_errors(&[
        ("object A {\n  def f(n: Int) =\n    f(n - 1)\n}\n", Some(44), "f"),
        ("object A {\n  val x =\n    y\n  def g = 1; val y = x\n}\n", Some(45), "x\n}"),
        ("class A {\n  def h: Int = {\n    def f(x: Int) = f(x); 1 }\n}\n", Some(44), "f"),
        (
            "object A {\n  def f(x: Any) = x match {\n    case 1 => f(2)\n    case _ => 3 }\n}\n",
            Some(44),
            "f(",
        ),
        ("class A {\n  val x: y.type = ???\n  val y: x.type = ???\n}\n", Some(46), "y: x"),
        (
            "object A {\n  val v = a(1)\n  transparent inline def a(x: Int): Any = v\n}\n",
            Some(46),
            "transparent",
        ),
    ]);
    check(
        &[],
        &[
            "object A { def f(x: Int): Int = if x == 0 then 1 else g(x - 1); def g(x: Int) = f(x) }\n",
            "object A { lazy val x: Int = y; lazy val y = x }\n",
            "class A { def f(x: Int) = x }\nclass B extends A { override def f(x: Int) = super.f(x) }\n",
            "object A { val x = 1; def f = { val x = A.x; x } }\n",
            "object A { given g: Int = h; def h = summon[Int] }\n",
            "object A { implicit val s: String = \"a\"; val t = implicitly[String] }\n",
        ],
    );
}

/// A cycle that dotty does not meet, as it checks overrides once all is typed and passes over an
/// extension method being completed, is not an error; nor is the protected body retainer of a
/// protected inline method (#765).
#[test]
fn cycles_only_our_order_meets_are_no_errors() {
    if universe().is_none() {
        return;
    }
    let accepted = [
        "def foo =\n  class Bar {\n    lazy val c =\n      class Baz extends Foo\n      new Baz()\n  }\n  \
         val bar: Bar = new Bar()\n  trait Foo {\n    def s = bar.c\n  }\n",
        "trait Env {\n  def look(n: String): Int\n  def rec(name: String, expr: Env => Int) =\n    new Env {\n      \
         def look(n: String): Int = if n == name then expr(this) else Env.this.look(n)\n    }\n  \
         def extend(name: String, v: Int) = rec(name, env => v)\n}\n",
        "opaque type Inlined[T] = T\nobject Inlined:\n  extension [T](inlined: Inlined[T]) def value: T = inlined\n  \
         def forced[T](value: Any): Inlined[T] = value.asInstanceOf[T]\n  extension [T <: Int](lhs: Inlined[T])\n    \
         def max[R <: Int](rhs: Inlined[R]) =\n      forced[Int](lhs.value max rhs.value)\n",
    ];
    for text in accepted {
        assert!(!matches!(typed(text), Some(Err(Fallback::Errors(_)))), "{text}");
    }
    check(
        &[],
        &[
            "trait V { protected def m: Int; def n: Int = m }\nobject O extends V { protected inline def m: Int = 3 }\n",
        ],
    );
}

/// A type member whose bounds exclude each other is an error at the concrete class, local type or
/// opaque type, not in a trait or abstract class (#765).
#[test]
fn conflicting_bounds_are_reported_where_the_class_is_concrete() {
    check_first_errors(&[
        ("class A\nobject O { type T >: Any <: Nothing }\n", None, "O"),
        ("trait A { type T >: String <: Int }\nclass B extends A\n", None, "B"),
        ("trait A { type T >: String <: Int }\nobject O {\n  val x = new A {}\n}\n", None, "x"),
        ("object O { def f = {\n  type T >: Any <: Nothing\n  1 } }\n", None, "T"),
        ("class A\nobject O { opaque type T <: String = Int }\n", None, "O"),
        ("trait O {\n  opaque type T <: String = Int\n}\n", None, "T"),
        ("trait P { opaque type A = Int; type B >: Int <: A }\nobject Q extends P\n", None, "Q"),
    ]);
    check(
        &[],
        &[
            "trait A { type T >: Any <: Nothing }\nabstract class B { type T >: String <: Int }\n",
            "trait A { type T >: Nothing <: Int }\nclass B extends A { type T = Int }\nobject O extends A\n",
            "trait I[+A]\ntrait A extends I[Int]\ntrait B extends I[Any]\nclass C extends A with B\n",
            "object O { opaque type T <: AnyVal = Int; opaque type S >: Int = Any }\n",
            "object O {\n  opaque type A = Any\n  opaque type B[N <: Tuple, +V <: Tuple] >: V <: A = V\n  type C[X] >: X <: A\n}\n",
            "opaque type A = Any\nopaque type B >: Int <: A = Int\nclass C { opaque type A = Any; type B >: Int <: A }\n",
        ],
    );
}

/// Two definitions of a block with one name conflict also where a class could overload them.
#[test]
fn local_definitions_of_one_name_conflict() {
    check_first_errors(&[(
        "object A { def f = {\n  def g(x: Int) = 1\n  def g(x: String) = 2\n  g(1) } }\n",
        Some(161),
        "g(x: String",
    )]);
    check(
        &[],
        &[
            "object A { def f = { def g(x: Int) = 1; { def g(x: String) = 2; g(\"\") } } }\n",
            "object A { def f = { class C; object C; val x = new C; x } }\n",
            "object A { def f = { given [A] => List[A] = ???; given [A] => Option[A] = ???; 3 } }\n",
        ],
    );
}

/// The last line of `DoubleDefinition` follows how the signatures match, an override whose
/// inherited alternatives are all overridden in the class overrides nothing (E037), and a
/// concrete class inheriting type members with conflicting bounds cannot be instantiated (#764).
#[test]
fn double_definition_details_and_overrides_of_overridden_alternatives() {
    let same_type = "have the same type (): String after erasure.\n\nConsider adding";
    check(
        &[
            ("object O {\n  def x: Int = 1\n  def x: String = \"\"\n}\n", same_type),
            (
                "object O {\n  def x[T]: Int = 1\n  def x: Int = 2\n}\n",
                "have the same type (): Int after erasure.",
            ),
            (
                "object O {\n  def x: Int = 1\n  def x(): String = \"\"\n}\n",
                "line 3\nneither has parameters.",
            ),
            (
                "object O {\n  def x(): Int = 1\n  def x(): String = \"\"\n}\n",
                "have matching parameter types.",
            ),
            (
                "class C {\n  var x = 1\n  def x_=(v: Int) = ()\n}\n",
                "def x_=(v: Int): Unit in class C at line 3\n",
            ),
            (
                "import scala.annotation.targetName\nobject O {\n  @targetName(\"z\") def f(x: List[Int]) = 1\n  \
                 @targetName(\"z\") def f(x: List[String]) = 2\n}\n",
                "have the same type (x: List): Int after erasure.",
            ),
            (
                "def f(x: List[Int]) = 1\ndef f(x: List[String]) = 2\n",
                "in the top-level definitions in package <empty>",
            ),
            (
                "trait A { def g(x: Int): Int }\nclass B extends A {\n  override def g(x: String): Int = 1\n  \
                 def g(x: Int): Int = 2\n}\n",
                "method g overrides nothing",
            ),
            (
                "trait A { type T = Int }\ntrait B { type T = String }\nclass C extends A with B\n",
                "class C cannot be instantiated since it has a member T with possibly conflicting bounds",
            ),
        ],
        &[],
    );
    let Some(Err(Fallback::Errors(d))) =
        typed("class C {\n  var x = 1\n  def x_=(v: Int) = ()\n}\n").filter(|_| universe().is_some())
    else {
        return;
    };
    assert!(d.unique()[0].message.ends_with("at line 3\n"), "{}", d.unique()[0].message);
    let Some(Err(Fallback::Errors(d))) = typed(
        "import scala.annotation.targetName\nobject O {\n  @targetName(\"z\") def f(x: List[Int]) = 1\n  \
         @targetName(\"z\") def f(x: List[String]) = 2\n}\n",
    ) else {
        panic!("no errors");
    };
    assert!(!d.unique()[0].message.contains("Consider"), "{}", d.unique()[0].message);
}

/// An inline match whose type pattern applies an opaque type or `NamedTuple` outside its scope to
/// a type variable does not reduce, an error (scala-cli 3.9.0: `cannot reduce inline match`); one
/// with a concrete argument, and one inside the opaque type's scope, reduce.
#[test]
fn inline_matches_on_opaque_types_with_type_variables_do_not_reduce() {
    let call = |pattern: &str, arg: &str| {
        format!(
            "import scala.compiletime.*\nopaque type Op[A] = List[A]\n\
             inline def f[T]: String = inline erasedValue[T] match {{\n  case _: {pattern} => \"x\"\n}}\n\
             def g = f[{arg}]\n"
        )
    };
    let no_case = "cannot reduce inline match";
    check(
        &[
            (&call("IArray[t]", "IArray[Int]"), no_case),
            (&call("NamedTuple.NamedTuple[ns, vs]", "(a: Int, b: String)"), no_case),
        ],
        &[&call("IArray[Int]", "IArray[Int]"), &call("Op[t]", "Op[Int]")],
    );
}

/// A block whose function type takes a match type over a local value takes `Nothing` (#1039; dotty
/// takes the bound `List[Int] | String`, upstream bug 90), so a call with a `String` is a mismatch.
#[test]
fn block_types_take_nothing_for_match_types_over_local_values() {
    let program = |call: &str| {
        format!(
            "trait T {{\n  type X\n  def f: (X match {{ case Int => List[Int]; case _ => String }}) => Unit\n}}\n\
             class I extends T {{ type X = Int; def f = (l: List[Int]) => println(l.head + 1) }}\n\
             object Test {{\n  def main(args: Array[String]): Unit = {{\n    \
             val g = {{ val y: T = new I; y.f }}\n    {call}\n  }}\n}}\n"
        )
    };
    check(&[(&program("g(\"s\")"), "Required: Nothing")], &[&program("val h: Nothing => Unit = g")]);
}

/// The inferred type of a call whose result type takes a match type over an unstable argument
/// takes the bound, as dotty's, and the call does not conform to it (scala-cli 3.9.0: E007
/// `Required: List[Int] | String => Unit`); only the avoidance of a block takes `Nothing` (#1039).
#[test]
fn skolem_results_take_the_bound_for_match_types_over_unstable_arguments() {
    let program = |result: &str| {
        format!(
            "trait T {{\n  type X\n  def f: (X match {{ case Int => List[Int]; case _ => String }}) => Unit\n}}\n\
             object Test {{\n  \
             def mk(y: T): (y.X match {{ case Int => List[Int]; case _ => String }}) => Unit = y.f\n  \
             def t: T = ???\n  def g{result} = mk(t)\n}}\n"
        )
    };
    check(&[(&program(""), "Required: List[Int] | String => Unit")], &[&program(": Nothing => Unit")]);
}

/// A transparent inline given whose inline match calls `summonInline` in a case fails to reduce
/// for a type no case matches, an error (#1038; scala-cli 3.9.0: `cannot reduce inline match`),
/// and `summonFrom` takes its default case past it.
#[test]
fn unreduced_inline_matches_calling_summon_inline_are_errors() {
    let program = |call: &str| {
        format!(
            "import scala.compiletime.*\nclass Show[T](val s: String)\nobject Show {{\n  \
             transparent inline given derived[T]: Show[T] = inline erasedValue[T] match {{\n    \
             case _: Option[t] => Show[T](\"opt \" + summonInline[Show[t]].s)\n  }}\n}}\n\
             inline def sg[T]: String = summonFrom {{ case s: Show[T] => s.s; case _ => \"none\" }}\n\
             def g = {call}\n"
        )
    };
    check(&[(&program("Show.derived[String].s"), "cannot reduce inline match")], &[&program("sg[String]")]);
}

#[test]
fn inferred_class_bounds_whose_this_is_outside_a_bound() {
    let id = "def id[T](t: T): T = t\n";
    check(
        &[(
            &format!(
                "import scala.language.reflectiveCalls\ntrait K[N <: {{ def foo: Int }}]\n{id}\
                 val m = id {{ class M extends K[M] {{ def foo = 1 }}; new M }}\n"
            ),
            "Type argument this does not conform to upper bound Object{def foo: Int}",
        )],
        &[
            &format!(
                "{id}trait Node[N <: Node[N]] {{ def next: N }}\n\
                 val n = id {{ class M extends Node[M] {{ def next = new M }}; new M }}\n"
            ),
            &format!("{id}val r = id {{ class C extends Ordered[C] {{ def compare(o: C) = 0 }}; new C }}\n"),
        ],
    );
}

/// An `update inline def` and a `transparent var` of a `Mutable` class are typed, while `inline`
/// on a variable and `lazy` on an `update` value are E156 (#1079, dotty's `tests/run/errorhandling`).
#[test]
fn inline_update_methods_but_no_inline_variables() {
    let header = "//> using options -language:experimental.captureChecking,experimental.separationChecking
import caps.Mutable
class Counter extends Mutable:
  private var n = 0
  update def add(): Unit = n += 1\n";
    let update = format!("{header}  update inline def inc(): Unit = add()\n");
    let lazy_update = format!("{header}  update lazy val m: Int = n\n");
    let transparent_var = format!("{header}  transparent var t = 1\n");
    check(&[], &[&update, &transparent_var]);
    check_codes(&[
        ("class C:\n  inline var x: Int = 1\n", &[(156, "x: Int")]),
        (&lazy_update, &[(156, "m: Int")]),
    ]);
}

/// An `update def` stands in a class extending `Stateful`, as `Mutable` classes do (#1097).
#[test]
fn update_methods_outside_stateful_classes() {
    let header = "//> using options -language:experimental.captureChecking,experimental.separationChecking\n";
    let class =
        |parent: &str| format!("{header}class C{parent}:\n  var n = 0\n  update def inc(): Unit = n += 1\n");
    check(
        &[(&class(""), "Update method inc must be declared in a class extending the `Stateful` trait.")],
        &[&class(" extends caps.Mutable")],
    );
}

/// A wildcard argument nested in an argument of a path's type is not captured on the path, also
/// when the path's type has the wildcard's class as a base class (E007).
#[test]
fn nested_wildcards_are_not_captured_on_the_path() {
    let classes = "class C[X](val x: X)\nclass Box[A](val a: A) extends C[Int](1)\n";
    let covariant = "class C[X](val x: X)\nclass Box[+A](val a: A) extends C[Int](1)\n";
    check_codes(&[
        (&format!("{classes}def f(p: Box[C[?]]): Box[C[Int]] = p\n"), &[(7, "p\n")]),
        (&format!("{covariant}def f(p: Box[C[?]]): Box[C[Int]] = p\n"), &[(7, "p\n")]),
    ]);
}

/// Two type pattern variables of an F-bounded trait are each bounded by their own argument,
/// `t <: Ord[t]`, so a value of the one is no argument of the other's method (upstream bug 47).
#[test]
fn f_bounded_pattern_variables_bound_by_themselves() {
    let ord = "trait Ord[T <: Ord[T]] { def self: T; def less(o: T): Boolean }\n";
    check_codes(&[(
        &format!(
            "{ord}def n(a: Any, b: Any) = (a, b) match {{\n  \
             case (x: Ord[t], y: Ord[u]) => x.self.less(y.self.self)\n  case _ => false\n}}\n"
        ),
        &[(7, "self)\n")],
    )]);
    check(
        &[],
        &[
            &format!(
                "{ord}def f(a: Any) = a match {{\n  \
                 case x: Ord[t] => x.self.less(x.self.self) || x.less(x.self)\n  case _ => false\n}}\n"
            ),
            &format!("{ord}def g(a: Ord[?]) = a match {{ case x: Ord[t] => x.less(x.self) }}\n"),
            &format!("{ord}def h(a: Any) = a match {{ case x: Ord[?] => x.self; case _ => a }}\n"),
            &format!(
                "{ord}class I extends Ord[I] {{ def self = this; def less(o: I) = true }}\n\
                      def i(a: Ord[I]): I = a match {{ case x: Ord[t] => x.self }}\n\
                      def j(a: Ord[?]) = a match {{ case x: Ord[t] => x.self }}\n"
            ),
            "trait F[A <: List[B], B] { def a: A; def b: B }\n\
             def k(f: Any) = f match { case f: F[a, b] => f.a.headOption.toList :+ f.b; case _ => Nil }\n",
        ],
    );
}

/// A `summonInline` that fails inside an inline implicit an implicit search expanded is E172 at the
/// end of the call the search is for, not under all of it (#694).
#[test]
fn a_failing_summon_inline_in_an_expanded_implicit() {
    check_codes(&[(
        "import scala.annotation.implicitNotFound\nimport scala.compiletime.summonInline\n\
         @implicitNotFound(\"Could not find Sc for type ${T}\")\ntrait Sc[T]\n\
         object Sc { inline def derived[T]: Sc[T] = summonInline[Sc[T]] }\n\
         case class Unknown(s: String)\ntrait Foo[T]\nobject Foo {\n\
         implicit inline def viaSc[T]: Foo[T] = { Sc.derived[T]; new Foo[T] {} }\n\
         implicit def fb[T](implicit d: DummyImplicit): Foo[T] = new Foo[T] {}\n}\n\
         def run = println(summon[Foo[Unknown]] != null)\n",
        &[(172, " != null")],
    )]);
}

/// A value of a wrong type assigned to a `var` whose type was inferred is E007 (#703).
#[test]
fn assignments_to_a_var_of_an_inferred_type() {
    check_codes(&[
        (
            "//> using options -Yexplicit-nulls\n\
             object P { var s = \"a\" * 2; def f(): Unit = s = null }\n",
            &[(7, "null }")],
        ),
        (
            "//> using options -Yexplicit-nulls\n\
             object P { def f(a: String, b: String): Unit = { var s = a + b; s = null } }\n",
            &[(7, "null }")],
        ),
    ]);
}

/// A mismatch shows an inline value with its constant type, as `(D.k : (1 : Int))` (#826).
#[test]
fn a_mismatch_of_an_inline_value() {
    check(
        &[(
            "object D { inline val k = 1 }\nimport D.k\nobject O { val x: String = k }\n",
            "Found:    (D.k : (1 : Int))",
        )],
        &[],
    );
}

/// A `@static` field after another field is refused also when a use of the object comes first.
#[test]
fn static_fields_after_others_used_before_their_object() {
    let (user, owner) = (
        "class User { def n = T.x }\n",
        "class T\nobject T {\n  val y = 1\n  @annotation.static val x = 10\n}\n",
    );
    let refusal = "unsupported @static member CheckStatic rejects";
    check(&[(&format!("{user}{owner}"), refusal), (&format!("{owner}{user}"), refusal)], &[]);
}

/// Applications of type members to a lambda's parameter, avoided for the variable the lambda's
/// result bounds, do not become applications to its type where that is unsound.
#[test]
fn avoided_applications_keep_their_approximations() {
    check(
        &[
            (
                "class Inv[A](var a: A)\ntype InvOf[X] = Inv[X]\n\
                 def inv(xs: List[String]) = xs.map(x => new Inv[x.type](x): InvOf[x.type])\n\
                 def use = { val i: Inv[String] = inv(List(\"q\")).head; i.a = \"z\" }\n",
                PLAIN_MISMATCH,
            ),
            (
                "trait Ops[F[_]]:\n  def lift[A](a: A): F[A]\n  \
                 def m(xs: List[String]): List[F[String]] = xs.map(x => lift[x.type](x))\n",
                PLAIN_MISMATCH,
            ),
            (
                "type M[X] = X match\n  case Int => String\n  case _ => Boolean\ndef f[X](x: X): M[X] = ???\n\
                 def g[T](xs: List[T]) = xs.map(x => f[x.type](x))\ndef h[T](xs: List[T]): List[M[T]] = g(xs)\n",
                "Required: List[M[T]]",
            ),
        ],
        &[
            "trait Ops[F[+_]]:\n  def lift[A](a: A): F[A]\n  def m(xs: List[String]) = xs.map(x => lift[x.type](x))\n  \
           def n(xs: List[String]): List[F[String]] = m(xs)\n",
        ],
    );
}

/// An any-kinded argument is accepted where the alias takes one, and the type that results is
/// refused for a value if it is any-kinded too.
#[test]
fn any_kinded_arguments_of_aliases() {
    let defs = "object O {\n  type A[X <: AnyKind] = X\n  type C[M, X <: AnyKind] = M\n  \
                opaque type D[X <: AnyKind] = Int\n  opaque type E[X <: AnyKind] = X\n  type F[M, X] = M\n}\n";
    let rejected = [
        ("def f(x: O.A[AnyKind]) = 1\n", "Missing type parameter for O.A[AnyKind]"),
        ("def f(x: O.E[AnyKind]) = 1\n", "Missing type parameter for O.E[AnyKind]"),
        ("def f[X <: AnyKind](x: O.A[X]) = 1\n", "Missing type parameter for"),
        ("def f[X <: AnyKind](x: O.E[X]) = 1\n", "Missing type parameter for"),
        ("def f(x: O.F[Int, AnyKind]) = 1\n", "unsupported AnyKind argument"),
    ];
    for (code, error) in rejected {
        check(&[(&format!("{defs}{code}"), error)], &[]);
    }
    check(
        &[],
        &[
            &format!("{defs}def f(x: O.C[Int, AnyKind]): Int = x\n"),
            &format!("{defs}def f[X <: AnyKind](x: O.D[AnyKind], y: O.D[X], z: O.C[Int, List]) = 1\n"),
        ],
    );
}

/// A type member bounded by `AnyKind` is the type of a value where its prefix narrows it.
#[test]
fn any_kinded_members_narrowed_by_their_prefix() {
    let defs = "trait T { type X <: AnyKind; type Y = X }\ntrait Up[A <: AnyKind] { type X <: A }\n";
    let accepted = [
        "def f(t: T { type X <: Int }, x: t.X): Int = x\n",
        "def f(t: T { type X <: Int }, x: t.Y): Int = x\n",
        "def f(t: Up[Int], x: t.X): Int = x\n",
        "trait U { type X }\ndef f(t: T & U, x: t.X): Int = 1\n",
        "trait D { this: T { type X <: String } => def h(x: X): Int = x.length }\n",
    ];
    let rejected = ["def f(t: T, x: t.X) = 1\n", "def f(t: T { type X <: AnyKind }, x: t.X) = 1\n"];
    for code in accepted {
        check(&[], &[&format!("{defs}{code}")]);
    }
    for code in rejected {
        check(&[(&format!("{defs}{code}"), "Missing type parameter for t.X")], &[]);
    }
}

/// Duplicate members of one class that are no methods with parameters are reported as conflicting:
/// a parameter accessor beside a method, a value beside an object of its name.
#[test]
fn duplicate_members_without_parameters_conflict() {
    check(
        &[
            ("case class Foo(foo: Int) {\n  inline def foo = (foo)\n}\n", "Conflicting definitions:"),
            ("object Foo {\n  val foo = Nil\n  object foo\n  foo.size\n}\n", "Conflicting definitions:"),
        ],
        &[],
    );
}

/// A value class result of a structural member read through `reflectiveSelectable` is refused if
/// its underlying value may be a boxed value of the class, and taken as dotty does through a
/// `Selectable` of its own.
#[test]
fn structural_value_class_results_that_may_hold_their_box_are_refused() {
    let defs = "import scala.reflect.Selectable.reflectiveSelectable\n\
        trait S extends Any\nclass V(val a: Any) extends AnyVal\nclass W[A](val a: A) extends AnyVal\n\
        class Q(val s: S) extends AnyVal with S\nclass M(val i: Int) extends AnyVal\n\
        class R(m: Map[String, Any]) extends Selectable { def selectDynamic(n: String): Any = m(n) }\n";
    let error = "unsupported a structural member through reflectiveSelectable of a value class";
    let rejected = [
        "def f(r: AnyRef { def v: V }) = r.v",
        "def f(r: AnyRef { def w: W[Any] }) = r.w",
        "def f[T](r: AnyRef { def w: W[T] }) = r.w",
        "def f(r: AnyRef { def q: Q }) = r.q",
    ];
    let accepted = [
        "def f(r: AnyRef { def m: M }) = r.m",
        "def f(r: AnyRef { def w: W[String] }) = r.w",
        "def f(r: R { val v: V }) = r.v",
        "def f(r: reflect.Selectable { def v: V }) = r.v",
    ];
    let rejected: Vec<_> = rejected.iter().map(|c| (format!("{defs}{c}\n"), error)).collect();
    let rejected: Vec<_> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    let accepted: Vec<_> = accepted.iter().map(|c| format!("{defs}{c}\n")).collect();
    check(&rejected, &accepted.iter().map(String::as_str).collect::<Vec<_>>());
}

/// An opaque type is seen through a value of a type `K & this.type` in its class `K`, not through
/// another instance, from a subclass or from outside (#1405).
#[test]
fn opaque_types_of_values_of_this_type_are_seen_in_their_class_only() {
    let class = "class K {\n  opaque type T = Int\n  val v: T = 1\n  val o: K = this\n  \
                 val p: K & this.type = this\n  def a: Int = p.v\n}\n";
    let in_class = |member: &str| class.replace("  def a", &format!("  {member}\n  def a"));
    let rejected = [
        (in_class("def b: Int = o.v"), "K.this.o.T"),
        (in_class("def b(k: K, x: k.type & K): Int = x.v"), "x.T"),
        (format!("{class}class L extends K {{ def b: Int = p.v }}\n"), "L.this.p.T"),
        (in_class("type O = o.type; val q: O = o; def b: Int = q.v"), "K.this.q.T"),
        (in_class("def b(x: this.type | o.type): Int = x.v"), "x.T"),
        (format!("{class}def b(k: K): Int = k.p.v\n"), "k.p.T"),
    ];
    let rejected: Vec<_> = rejected.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    check(&rejected, &[class]);
}

/// A `summonInline` no implicit supplies in a reduced inline match is E172 at the call with the
/// type's `implicitNotFound` text (dotty's `neg/summonInline.scala`); local definitions whose
/// `@targetName` clashes in their block are errors, those whose target names do not are accepted
/// (`neg/targetName-early.scala`), a `@targetName` without one argument is the error of its
/// constructor call; a mirror mismatch names an open variable in a `where:` clause
/// (`neg/deriving-from-product-typed.scala`).
#[test]
fn missing_summons_local_target_names_and_mirrors_of_open_elements() {
    let summon = "import scala.compiletime.summonInline\n@annotation.implicitNotFound(\"Missing One\") trait M1\n\
                  @annotation.implicitNotFound(\"Missing Two\") trait M2\n\
                  transparent inline def check[T <: Int](inline t: T): Any = inline t match\n  \
                  case 1 => summonInline[M1]\n  case 2 => summonInline[M2]\n\
                  val m1 = check(1)\nval m2 = check(2)\n";
    check_codes(&[(summon, &[(172, "(1)\n"), (172, "(2)\n")])]);
    let clashes = "import annotation.targetName\nclass G {\n  def f() = {\n    def bar = 1\n    \
                   @targetName(\"bar\") def baz = 2\n    @targetName(\"bam\") def x1 = 0\n    \
                   @targetName(\"bam\") def y1 = 0\n  }\n}\n";
    let unnamed = "import annotation.targetName\nobject N {\n  @targetName() def f = 1\n  \
                   @targetName(\"a\", \"b\") def g = 1\n  def h() = { @targetName() def k = 1; k }\n}\n";
    check_codes(&[
        (clashes, &[(0, "baz"), (0, "y1 = 0")]),
        (unnamed, &[(171, "targetName() def f"), (7, "\"a\", \"b\""), (171, "targetName() def k")]),
    ]);
    let mirror = "import deriving.Mirror\ncase class A(x: Int, y: String)\ncase class B(a: Any, b: Any)\n\
                  def i = summon[Mirror.ProductOf[A]].fromProductTyped(B(1, \"\"))\n";
    let text = "MirroredElemTypes mismatch, expected: (Any, Any), found:  = Elems.\n\n\
                where:    Elems is a type variable with constraint <: (Int, String)";
    check(
        &[(summon, "Missing One"), (mirror, text)],
        &["import annotation.targetName\n\
           def f() = { @targetName(\"bam\") def x1 = 40; x1 }\n"],
    );
}

/// `L <: In` known in a method body from `M >: L <: In` (#1346) is not known where a result type
/// is inferred, of the types of the class (E007), nor beside the body; it lets no type argument
/// (E057) nor override (E164) pass, gives no member of an upper bound (E008), and no given, view or
/// extension of another scope fits by it (E172, E007, E008).
#[test]
fn bounds_known_in_method_bodies_only() {
    let inferred = "class C[In, L] {\n  def f[I <: In, M >: L <: I](l: L) = { val x: In = l; x }\n}\n";
    let field = "trait C[In, L, M >: L <: In](l: L) {\n  def f: In = l\n  val x: In = l\n}\n";
    let after = "class C[In, L](l: L) {\n  def f[M >: L <: In]: In = l\n  def g: In = { def h[M >: L <: In]: In = l; h; l }\n}\n";
    let case = "enum B[T] { case I extends B[Int] }\nclass C[T](t: T) {\n  \
                def f(b: B[T]) = b match { case B.I => val x: Int = t; x }\n}\n";
    let argument = "class S[In, L] {\n  def g[A <: In](a: A): Int = 1\n  \
                    def f[I <: In, M >: L <: I](l: L): Int = g[L](l)\n  \
                    def h[I <: In, M >: L <: I](l: L, o: Option[Int]): Int = o match {\n    \
                    case Some(x) => g[L](l: L)\n    case None => 0\n  }\n}\n";
    let overriding = "def f[L, In, M >: L <: In](l: L): Int = {\n  trait A { def x: In }\n  \
                      class B extends A { def x: L = l }\n  1\n}\n";
    let member = "def f[L, M >: L <: String](l: L): Int = l.length\n";
    let local_type = "def f[L, In, M >: L <: In](l: L): Int = { type T >: L <: In; 1 }\n";
    let call = "class Num; class Sub extends Num\nobject B { def two[A, C <: A](a: A, c: C): Int = 1 }\n\
                def m[P <: Num, Q >: Sub <: P](p: P, sub: Sub): Int = B.two[P, Sub](p, sub)\n";
    check_codes(&[
        (call, &[(57, "Sub](p")]),
        (inferred, &[(7, "l; x")]),
        (field, &[(7, "l\n}")]),
        (after, &[(7, "l }")]),
        (case, &[(7, "t; x")]),
        (argument, &[(57, "L](l)\n"), (57, "L](l: L)")]),
        (overriding, &[(164, "x: L =")]),
        (member, &[(8, "length")]),
        (local_type, &[(0, "T >:")]),
    ]);

    let given =
        "class Box[+A]\ndef f[L, In, M >: L <: In](using c: Box[L]): Box[In] = summon[Box[In]]\ndef z = 1\n";
    let companion = "class Box[+A]\nobject Box { given Box[Int] = new Box[Int] }\n\
                     def f[I, M >: Int <: I]: Box[I] = summon[Box[I]]\ndef z = 1\n";
    let view = "import language.implicitConversions\ngiven Conversion[String, Int] = _.length\n\
                def f[I, M >: Int <: I](text: String): I = text\n";
    let extension = "trait T[A] { extension (a: A) def foo: Int }\n\
                     def f[L, In, M >: L <: In](l: L)(using t: T[In]): Int = l.foo\n";
    check_codes(&[
        (given, &[(172, "\ndef z")]),
        (companion, &[(172, "\ndef z")]),
        (view, &[(7, "text\n")]),
        (extension, &[(8, "foo\n")]),
    ]);
}

/// A concrete class whose type parameter has conflicting bounds is rejected at its name (#1346): its
/// methods take an `L` for an `In`, and `fromProduct` of a mirror of `C[Int, String, ?]` creates one
/// without evidence. An abstract class or trait with such a parameter is accepted, and so is a local
/// class whose bounds the method around it relates; a type member with such bounds is not.
#[test]
fn conflicting_bounds_of_class_type_parameters() {
    let mirror = "import scala.deriving.Mirror\ncase class C[In, L, M >: L <: In](l: L) { def f: In = l }\n\
                  def g = summon[Mirror.ProductOf[C[Int, String, ?]]].fromProduct(Tuple1(\"a\")).f\n";
    let inner = "class O[A, B] { class I[M >: A <: B]; trait J[M >: A <: B] }\n";
    let local = "def f[A, B](a: A): Int = { class K[N >: A <: B]; 1 }\n";
    let known = "def f[A, B, M >: A <: B](a: A): Int = { class K[N >: A <: B]; 1 }\n";
    let member = "def f[A, B, M >: A <: B](a: A): Int = { class K { type N >: A <: B }; 1 }\n";
    check_codes(&[
        ("class C[T >: String <: Int]\n", &[(0, "C[")]),
        (mirror, &[(0, "C[In")]),
        (inner, &[(0, "I[")]),
        (local, &[(0, "K[")]),
        (member, &[(0, "N >:")]),
    ]);
    let accepted = [
        "abstract class C[A, B, M >: A <: B]\ntrait D[A, B, M >: A <: B]\n",
        "class C[L <: In, In, M >: L <: In]\nclass D[A <: AnyRef, X >: A <: AnyRef]\n",
        known,
    ];
    check(&[], &accepted);
}

/// The definitions the programs about the implicit scope of a type share.
const CASES: &str = "import scala.language.implicitConversions\nenum W[T] { case WI extends W[Int] }\n\
                     class Sh[A](val s: String)\n";

/// A given, conversion or extension method in the implicit scope of a type that fits only by what a
/// case tells about a type parameter is not found: it is compared outside the case (#1372, #944).
#[test]
fn implicits_of_a_type_scope_fitting_only_by_a_case_are_not_found() {
    let with = |rest: &str| format!("{CASES}{rest}");
    let given = with(
        "object Sh { given i: Sh[Int] = Sh(\"int\") }\n\
         def h[X](w: W[X]): String = w match { case W.WI => summon[Sh[X]].s }\n",
    );
    let contravariant = "enum W[T] { case WI extends W[Int] }\nclass Sh[-A](val s: String)\n\
                         object Sh { given i: Sh[Int] = Sh(\"int\") }\n\
                         def h[X](w: W[X]): String = w match { case W.WI => summon[Sh[X]].s }\n";
    let inside = with(
        "object Sh { given i: Sh[List[Int]] = Sh(\"ints\") }\n\
         def h[X](w: W[X]): String = w match { case W.WI => summon[Sh[List[X]]].s }\n",
    );
    let nested = with(
        "object Sh { given i: Sh[Int] = Sh(\"int\") }\nclass Foo[A]\n\
         object Foo { given f: [A] => (s: Sh[A]) => Foo[A] = Foo() }\n\
         def h[X](w: W[X]): Foo[X] = w match { case W.WI => summon[Foo[X]] }\ndef z = 1\n",
    );
    let view = with(
        "object Sh { implicit def toS(s: Sh[Int]): String = \"view\" }\n\
         def h[X](w: W[X], s: Sh[X]): String = w match { case W.WI => s }\ndef z = 1\n",
    );
    let member = with(
        "object Sh { given c: Conversion[Sh[Int], String] = _ => \"view\" }\n\
         def h[X](w: W[X], s: Sh[X]): Int = w match { case W.WI => s.length }\n",
    );
    let extension = with(
        "object Sh { extension (s: Sh[Int]) def foo: String = \"ext\" }\n\
         def h[X](w: W[X], s: Sh[X]): String = w match { case W.WI => s.foo }\n",
    );
    let container = with(
        "class Ops { extension (s: Sh[Int]) def foo: String = \"ops\" }\n\
         object Sh { given ops: Ops = Ops() }\n\
         def h[X](w: W[X], s: Sh[X]): String = w match { case W.WI => s.foo }\n",
    );
    let undecided_container = with(
        "class Ev\nobject Ev { given a: Ev = Ev(); given b: Ev = Ev() }\n\
         class Ops { extension (s: Sh[Int]) def foo: String = \"ops\" }\n\
         object Sh { given ops: (e: Ev) => Ops = Ops() }\n\
         def h[X](w: W[X], s: Sh[X]): String = w match { case W.WI => s.foo }\n",
    );
    let deepened = with(
        "class R1 { def bar(x: Int): Int = 1 }\nclass R2 { def bar(x: Int): String = \"\" }\n\
         object Sh {\n  implicit def c1[T](s: Sh[T]): R1 = R1()\n  implicit def c2[T](s: Sh[T]): R2 = R2()\n}\n\
         def h[X](w: W[X], s: Sh[X]): X = w match { case W.WI => { val r: X = s.bar(1); r } }\n",
    );
    check_codes(&[
        (&deepened, &[(8, "bar(1)")]),
        (
            "sealed trait Ty[A]\ncase object TI extends Ty[Int]\n\
             def h[A](a: Ty[A], l: List[A]): Int = a match\n  case TI => l.sum\ndef z = 1\n",
            &[(172, "\ndef z")],
        ),
        (&given, &[(172, ".s }")]),
        (contravariant, &[(172, ".s }")]),
        (&inside, &[(172, ".s }")]),
        (&nested, &[(172, " }\ndef z")]),
        (&view, &[(7, "s }\ndef z")]),
        (&member, &[(8, "length")]),
        (&extension, &[(8, "foo }")]),
        (&container, &[(8, "foo }")]),
        (&undecided_container, &[(8, "foo }")]),
    ]);
}

/// Imported givens hide each other by the names they are defined with, not by those the imports
/// give them (#1370).
#[test]
fn renamed_givens_of_other_names_are_ambiguous_and_of_one_name_hidden() {
    let with = |body: &str| {
        format!(
            "class Absent\ncase class K(s: String)\nobject P1 {{ given x: K = K(\"p1\") }}\n\
             object P2 {{ given x: K = K(\"p2\") }}\nobject P3 {{ given y: K = K(\"p3\") }}\n\
             object Q {{ given x(using Absent): K = K(\"q\") }}\ndef t: K = {{\n{body}\n}}\n"
        )
    };
    let ambiguous = [
        "import P1.x as a; import P3.y as a; summon[K]",
        "import P1.x as y; import P3.y as b; summon[K]",
        "given a: K = K(\"local\"); import P2.x as b; summon[K]",
        "given b: K = K(\"local\"); import P2.x as b; summon[K]",
    ];
    let hidden = [
        "import P1.x as a; import Q.x as b; summon[K]",
        "import P1.x as a; def f = { import Q.x as b; summon[K] }; f",
        "import P1.x as a; def f = { given x(using Absent): K = K(\"local\"); summon[K] }; f",
    ];
    for body in ambiguous.iter().chain(&hidden) {
        let text = with(body);
        let at = &body[body.find("summon[K]").expect("a search") + "summon[K]".len()..];
        check_codes(&[(&text, &[(172, &format!("{at}\n}}"))])]);
    }
}

/// Overloaded extension methods that type arguments and what follows them do not tell apart stay
/// ambiguous, also those of other numbers of type parameters, as in dotty (#1364).
#[test]
fn extension_overloads_with_type_arguments_stay_ambiguous() {
    let clauses = "trait P[T]\ngiven P[Int] = new P[Int] {}\nextension [F](s: F) {\n\
                   def two[A, B](using P[A], P[B]): String = \"2\"\ndef two[A](using P[A]): String = \"1\"\n\
                   def one[A](using P[A]): String = \"1\"\n}\n";
    let one = format!("{clauses}def r = 1.two[Int]\n");
    let two = format!("{clauses}def r = 1.two[Int, Int]\n");
    let single = format!("{clauses}def r = 1.one[Int]\n");
    let crossed = "extension [F](s: F) {\ndef f[A](x: Int, y: Any): String = \"1\"\n\
                   def f[A](x: Any, y: Int): String = \"2\"\n}\n";
    let ambiguous = format!("{crossed}def r = 1.f[Int](1, 2)\n");
    let told = format!("{crossed}def r = 1.f[Int](1, \"a\") + 1.f[Int](\"a\", 1)\n");
    let methods = "class R1 { def a = 1; def both = 1 }\nclass R2 { def b = 1; def both = 1 }\nobject F {\n\
                   def e(x: Int)[A]: R1 = new R1\ndef e(x: Int)[A](using DummyImplicit): R2 = new R2\n\
                   def f(x: Int)[A]: R1 = new R1\ndef f(x: Int)[A]()(using DummyImplicit): R2 = new R2\n}\n";
    let unlike = format!("{methods}def r = F.e(1)[Int].b\n");
    let both = format!("{methods}def r = F.f(1)[Int].both\n");
    let alike = format!("{methods}def r = F.e(1)[Int].both + F.f(1)[Int].a\n");
    let several = "Ambiguous overload";
    check(
        &[
            (&one, several),
            (&two, several),
            (&ambiguous, several),
            (&unlike, "value b is not a member of R1"),
            (&both, several),
        ],
        &[&single, &told, &alike],
    );
}

/// A constructor proxy is no value (E195), its `apply` no function value for a generic or
/// overloaded constructor or one with several clauses (E178), an empty clause (E100) or a leading
/// implicit one (E195); a private constructor is inaccessible (E173) (#1388).
#[test]
fn constructor_proxies_that_are_no_function_values() {
    if universe().is_none() {
        return;
    }
    let classes = "class Top(val i: Int)\nclass Gen[T](val t: T)\nclass Curried(a: Int)(b: Int)\n\
                   class Two(s: String) { def this(i: Int) = this(\"\") }\nclass Zero\n\
                   class Use(using i: Int)(s: String)\nclass Priv private (i: Int)\n\
                   abstract class Abs(i: Int)\ntype Alias = Top\n";
    let rejected = [
        ("val f = Top", 195),
        ("def f = Top.toString", 195),
        ("def f = (1: Any) match { case Top => 1 }", 195),
        ("def f = { Top.apply; 1 }", 178),
        ("val f = Gen.apply", 178),
        ("val f: Int => Gen[Int] = Gen.apply", 178),
        ("val f = Gen[Int]", 178),
        ("val f = Gen.apply[Int]", 178),
        ("val f = Curried.apply", 178),
        ("val f: Int => Two = Two.apply", 178),
        ("val f = Zero.apply", 100),
        ("val f = Use.apply", 195),
        ("val f = Priv.apply", 173),
    ];
    let codes = |text: &str| error_codes(text).into_iter().map(|(code, _)| code).collect::<Vec<_>>();
    for (line, code) in rejected {
        assert_eq!(codes(&format!("{classes}{line}\n")), [Some(code)], "{line}");
    }
    let abs = format!("{classes}val f = Abs.apply\n");
    let overloaded = format!("{classes}val f = Two(_)\n");
    let alias = format!("{classes}val f = List(1).map(Alias(_))\n");
    let accepted = format!(
        "{classes}val f = Top(_)\nval g = Top.apply\nval h: Int => Gen[Int] = Gen(_)\n\
         val i = Gen.apply[Int](_)\nval j: () => Zero = Zero.apply\nval k: Int => Two = Two(_)\n"
    );
    check(
        &[
            (&abs, "unsupported constructor proxy"),
            (&overloaded, "unsupported function parameter without a type"),
            (&alias, "unsupported constructor proxy"),
        ],
        &[&accepted],
    );
}

/// A member that only another case's type gives, or a private one, is not found through the type a
/// case gives a type parameter (#1386).
#[test]
fn members_of_types_known_by_other_cases_are_not_found() {
    let types = "enum W[T] { case WI extends W[Int]; case WB extends W[B] }\nclass B { private def p = 1; def q = 2 }\n";
    let other =
        format!("{types}def m[A](e: W[A], a: A): Any = e match {{ case W.WI => 1; case _ => a.toDouble }}\n");
    let private =
        format!("{types}def m[A](e: W[A], a: A): Any = e match {{ case W.WB => a.p; case _ => 1 }}\n");
    let known = format!(
        "{types}def m[A](e: W[A], a: A): Any = e match {{ case W.WI => a.toDouble; case W.WB => a.q }}\n"
    );
    check(
        &[
            (&other, "value toDouble is not a member of A"),
            (&private, "method p cannot be accessed as a member of B"),
        ],
        &[&known],
    );
}

/// A class, unlike an object, does not conform to the self type `Singleton` of its parent (E058).
#[test]
fn classes_of_parents_with_the_self_type_singleton() {
    let parent = "trait Named { this: Singleton => def name: String }\n";
    let class = format!("{parent}class C extends Named {{ def name = \"C\" }}\n");
    let object = format!("{parent}object O extends Named {{ def name = \"O\" }}\n");
    check(&[(&class, "illegal inheritance: self type C of class C")], &[&object]);
}

/// A conversion to a context function is tried with its implicit arguments, an ambiguous one of which
/// ends the search, and with the wildcards of its result not captured before they are applied; a
/// value whose `apply` a conversion gives is called by that, not by the extension of a given of its
/// name; a call no extension method of a given takes keeps its first error (#1454, #1462).
#[test]
fn conversions_and_extensions_of_givens_that_do_not_fit() {
    let types = "import scala.language.implicitConversions
class M(val n: String)
object M { implicit def any[A](a: A): M = M(\"companion\") }
class X
class Inv[T](val v: T)
def m(x: M) = x.n
def inv[T](x: Inv[T]) = x.v
class A1 { def foo(i: Int) = i; val name = \"a\" }
given ops: AnyRef with { extension (a: A1) { def foo(s: String): String = s; def name(s: String): String = s } }
object O { implicit def x(a: Int): X ?=> M = M(\"context\"); implicit def w(a: X): DummyImplicit ?=> Inv[?] = Inv(1)
";
    let ambiguous = format!("{types}  given a: X = X(); given b: X = X(); val s = m(1) }}\n");
    let uncaptured = format!("{types}  val s = inv(X()) }}\n");
    let applied = format!("{types}  val s = A1().name(\"b\") }}\n");
    let unfitting = format!("{types}  val s = A1().foo(true) }}\n");
    let fits = format!("{types}  given a: X = X(); val s = m(1); val t = A1().foo(\"b\") }}\n");
    check(
        &[
            (&ambiguous, "ambiguous"),
            (&uncaptured, "Required: Inv[T]"),
            (&applied, "Required: Int"),
            (&unfitting, "Required: Int"),
        ],
        &[&fits],
    );
}

/// No conversion boxes a number for a type variable whose upper bound is `AnyRef`, alone, with
/// `| Null`, in an intersection, through another variable or as the result of a type constructor
/// (#994, #1594).
#[test]
fn numbers_are_not_boxed_for_variables_bounded_by_object() {
    let box_view = "class Box[T](val t: T)\ngiven Conversion[Int, Box[Int]] = Box(_)\n";
    let constructor = format!("{box_view}def f[F[_], X](o: F[X]) = 1\nval a = f(2)\n");
    let object_constructor = format!("{box_view}def f[F[_] <: Object, X](o: F[X]) = 1\nval a = f(2)\n");
    let bounded_constructor = format!("{box_view}def f[F[X] <: Box[X], X](o: F[X]) = 1\nval a = f(2)\n");
    check_codes(&[
        ("def f[T <: Object](o: Option[T]): T = o.get\nval a = f(Option(1))\n", &[(7, "1)")]),
        ("def f[T <: Object](o: T): T = o\nval a = f(1)\n", &[(7, "1)")]),
        ("def f[T <: AnyRef | Null](o: T): T = o\nval a = f(1)\n", &[(7, "1)")]),
        ("def f[T <: AnyRef](o: T & Any) = o\nval a = f(1)\n", &[(7, "1)")]),
        ("def f[T <: AnyRef, U <: T](o: U) = o\nval a = f(1)\n", &[(7, "1)")]),
        ("def f[T <: AnyRef](o: T, p: T) = o\nval a = f(\"a\", 1)\n", &[(7, "1)")]),
        (
            "class V(val i: Int) extends AnyVal\ndef f[T <: AnyRef](o: T) = o\nval a = f(V(1))\n",
            &[(7, "(1)")],
        ),
        (&constructor, &[(7, "2)")]),
        (&object_constructor, &[(7, "2)")]),
    ]);
    check(
        &[(
            "given x: String = \"given\"\ndef g[T <: AnyRef, U <: AnyRef](using t: T & U): T = t\nval a = g\n",
            "No given instance of type T & U",
        )],
        &[&bounded_constructor],
    );
}

/// `x op= y` where neither `x.op=` nor the assignment `x = x op y` is typed is reported as a missing
/// member `op=` at the operator (E008, dotty's `typedApply` after a failed `typedOpAssign`), for a
/// value, a call and an assignment of a wrong type (#989, #1637).
#[test]
fn failed_operator_assignments_report_the_operator() {
    let call = "class S(val n: Int)\ndef tick: S = S(1)\nval a = tick >>= (n => tick)\n";
    check_codes(&[
        ("object O { val x = 1; def f(): Unit = { x += 1 } }\n", &[(8, "+= 1")]),
        (call, &[(8, ">>=")]),
        ("object O { var x = 1; def f(): Unit = { x += \"a\" } }\n", &[(8, "+= \"a\"")]),
        ("object O { val a = Array(1); def f(): Unit = { a(0) += foo } }\n", &[(8, "+= foo"), (6, "foo")]),
    ]);
    check(&[], &["object O { var xs = List(1); def f(): Unit = { xs ++= xs.map(a => a); xs ::= 3 } }\n"]);
}

/// A context function implements an abstract method with a `using` clause only, a function one with
/// an `implicit` or a plain clause; neither is a value of an abstract type bounded by such a trait.
#[test]
fn function_values_of_another_kind_than_the_abstract_method() {
    let traits = "trait U { def a(using Int): Int }\ntrait P { def a(x: Int): Int }\n\
                  trait I { def a(implicit x: Int): Int }\n";
    let using = format!("{traits}val s: U = (x: Int) => x + 1\n");
    let plain = format!("{traits}val s: P = (x: Int) ?=> x + 1\n");
    let implicit = format!("{traits}val s: I = (x: Int) ?=> x + 1\n");
    let bounded = format!("{traits}trait Q {{ type T <: U; def f: T = (x: Int) ?=> x }}\n");
    let function = "trait Q { type T <: Int ?=> Int; def f: T = (x: Int) ?=> x }\n";
    check_codes(&[
        (&using, &[(7, "(x: Int) =>")]),
        (&plain, &[(7, "(x: Int) ?=>")]),
        (&implicit, &[(7, "(x: Int) ?=>")]),
        (&bounded, &[(7, "(x: Int) ?=>")]),
        (function, &[(7, "(x: Int) ?=>")]),
    ]);
}

/// Failed assignments nested in each other's arguments are each typed once, the innermost
/// reported first: 2^20 times if each argument was typed twice.
#[test]
fn nested_failed_operator_assignments_are_typed_once() {
    const DEPTH: usize = 20;
    let (open, close) = ("{ x += ".repeat(DEPTH), "; 1 }".repeat(DEPTH));
    let source = format!("object O {{ var x = 1; def f() = {open}foo{close} }}\n");
    let mut errors: Vec<_> = source.rmatch_indices("+=").map(|(i, _)| (8, &source[i..])).collect();
    errors.insert(1, (6, &source[source.find("foo").expect("foo")..]));
    check_codes(&[(&source, &errors)]);
}

/// A member selected from a constructor proxy is missing from its object (E008); the proxy itself is
/// no value (E195) (#1415).
#[test]
fn missing_members_of_constructor_proxies() {
    check_codes(&[
        ("class Foo { def bar = Foo.Bar(1) }\n", &[(8, "Bar")]),
        ("class Foo { def bar = Foo.Bar }\n", &[(8, "Bar")]),
        ("class Foo[T](x: T)\nval a = Foo.of(1)\n", &[(8, "of")]),
        ("class Foo\nval f = Foo;\n", &[(195, "Foo;")]),
    ]);
}

/// A given hides an outer one of its name also where it does not fit itself (#1422).
#[test]
fn givens_hide_outer_givens_of_their_name() {
    let program = |name: &str| {
        format!(
            "trait T1[A] {{ def s: String }}
given x: [A] => T1[A] = new T1[A] {{ def s = \"outer\" }}
object K:
  given {name}: [F[X] <: Iterable[X], A] => T1[F[A]] = new T1[F[A]] {{ def s = \"inner\" }}
  def g[A](a: A)(using t: T1[A]) = t.s
  val r = g(Option(1));
"
        )
    };
    check_codes(&[(&program("x"), &[(172, ";")])]);
    check(&[], &[&program("y")]);
}

/// A conversion from the type behind an opaque type does not apply to a value of the opaque type
/// named by its path, inside the object that defines it (#1398).
#[test]
fn conversions_do_not_see_through_opaque_paths() {
    let program = |t: &str| {
        format!(
            "import scala.language.implicitConversions
class Foo(val shown: String)
given Conversion[Int, Foo] = i => new Foo(\"o\" + i)
object Ids:
  opaque type Id = Int
  val x: {t} = 3
  val a = x.shown
"
        )
    };
    check_codes(&[(&program("Ids.Id"), &[(8, "shown\n")])]);
    check(&[], &[&program("Int")]);
}

/// A type that is missing in a class with a self alias, in an anonymous class or as a parent is
/// reported as such (E006), a parent then also as no class type in the code of `typeCheckErrors`
/// (#1623, #1642).
#[test]
fn missing_types_of_classes_with_self_aliases_and_of_parents() {
    let anonymous = "trait FK[F[_], G[_]] { def apply[A](fa: F[A]): G[A] }
class Tup[F[_], G[_], A]
class C[F[_]] {
  type Id[A] = A
  private val k = new FK[Tup[Id, Id, Missing], Id] { def apply[A](fa: Tup[Id, Id, A]) = ??? }
}
";
    check_codes(&[
        ("trait Alt[F[_]] { self =>\n  def compose[G[_]]: Alt[Missing] = ???\n}\n", &[(6, "Missing")]),
        (anonymous, &[(6, "Missing")]),
        ("class C extends Missing { val a = 1 }\n", &[(6, "Missing")]),
        ("class B(x: Any)\nclass C extends B(foo) { val foo = 1 }\n", &[(6, "foo")]),
    ]);
}

/// Nothing but the root package is named `_root_`, whose members are packages only (#1380, #1511).
#[test]
fn the_root_package_is_not_defined_and_has_no_classes() {
    check_codes(&[
        ("object O { def f() = { val `_root_` = 1; 2 } }\n", &[(0, "_root_`")]),
        ("class C { def _root_ = 1 }\n", &[(0, "_root_")]),
        ("class C(_root_ : Int)\n", &[(0, "_root_")]),
        ("class Foo(i: Int)\nval a = new _root_.Foo\n", &[(8, "Foo\n")]),
        ("object Foo { def x = 1 }\nval a = _root_.Foo.x\n", &[(8, "Foo.x")]),
    ]);
    check(
        &[],
        &["package p { class Foo }\nclass Q { val f = new _root_.p.Foo; val g = _root_.scala.List(1) }\n"],
    );
}

/// A package and a Java class are no values (E119, #895).
#[test]
fn packages_and_java_classes_are_no_values() {
    check_codes(&[
        ("def f(x: java.util.concurrent.TimeUnit.type) = 1\n", &[(119, "TimeUnit")]),
        ("val a = scala.collection\n", &[(119, "collection")]),
    ]);
}

/// The `ordinal` of an enum is not defined by the user nor inherited (#1604).
#[test]
fn enums_do_not_define_their_ordinal() {
    check(
        &[
            (
                "enum E { case X, Y; def ordinal: Int ?=> String = \"o\" }\n",
                "the ordinal method of enum class E can not be defined by the user",
            ),
            (
                "trait T { def ordinal: Int = 1 }\nenum E extends T { case X, Y }\n",
                "enum class E can not inherit the concrete ordinal method of trait T",
            ),
        ],
        &["trait T { def ordinal: Int }\nenum E extends T { case X, Y }\n"],
    );
}

/// A function of a named tuple counts its parameters as one of a tuple does (E086, #1523).
#[test]
fn functions_of_named_tuples_with_a_wrong_number_of_parameters() {
    let rows = "val rows = List((a = 42, b = \"x\"), (a = 1, b = \"y\"))\n";
    check_codes(&[(&format!("{rows}val r = rows.map((p, q, r) => p)\n"), &[(86, "=> p")])]);
    check(&[], &[&format!("{rows}val r = rows.map((p, q) => p)\n")]);
}

/// A Java method's parameter of a type parameter takes no number where that is `Object`, one declared
/// `Object` does (#995).
#[test]
fn java_type_parameters_given_as_object_take_no_numbers() {
    check_codes(&[
        ("val a = java.util.Arrays.asList[Object](1)\n", &[(7, "1)")]),
        ("val a = java.util.stream.Stream.of[Object](1, 2)\n", &[(7, "1,"), (7, "2)")]),
        ("val a = java.util.Objects.requireNonNull[Object](1)\n", &[(7, "1)")]),
    ]);
    let accepted = "val l = new java.util.ArrayList[Any]; val a = l.add(1); val b = l.contains(1)
val c = java.util.Arrays.asList[Any](1, \"a\"); val d = java.util.Arrays.asList(1, \"a\")
val e = java.util.Objects.equals(1, 1); val f = java.util.Arrays.asList[Object](\"a\")
";
    check(&[], &[accepted]);
}

/// A call with explicit type arguments and a named argument its method lacks is not tried on a
/// converted receiver (#1489).
#[test]
fn named_arguments_after_type_arguments_do_not_convert() {
    let program = |call: &str| {
        format!(
            "import scala.language.implicitConversions
class A {{ def n[T](x: Int): String = \"A.n\" }}
class B {{ def n[T](y: Int): String = \"B.n\" }}
implicit def toB(a: A): B = B()
val r = {call}
"
        )
    };
    let direct = program("A().n[Int](y = 1)");
    if universe().is_some() {
        assert!(outcome(&direct).is_err_and(|e| !e.contains("does not support")), "{:?}", outcome(&direct));
    }
}

/// A type path does not go through a value selected from `super` (#1614).
#[test]
fn type_paths_through_values_of_super() {
    let classes = "class I[T]
trait A { type T }
object c extends A { type T = Int }
class Base { val p: c.type = c; type V = Int }
";
    let path = format!("{classes}class Sub extends Base {{ val b: I[super.p.T] = I() }}\n");
    let direct = format!("{classes}class Sub extends Base {{ val b: I[super.V] = I() }}\n");
    check(&[(&path, "super may be not be used on value p")], &[&direct]);
}

/// A variable, a by-name parameter and a call are no arguments of a parameter bounded by
/// `Singleton` (E007); a value and a variable of a singleton type are (#1123).
#[test]
fn variables_do_not_conform_to_singleton() {
    let id = "def id[T <: Singleton](x: T): T = x\n";
    check_codes(&[
        (&format!("{id}def f = {{ var v = \"s\"; id(v) }}\n"), &[(7, "v) }")]),
        (&format!("{id}def f(v: => String) = id(v)\n"), &[(7, "v)\n")]),
        (&format!("{id}def f = id(\"a\".length)\n"), &[(7, "\"a\"")]),
    ]);
    let accepted = format!(
        "{id}object O {{ val o = new Object; var w: o.type = o; def f(a: Int) = {{ id(a); id(w); id(3); id(O) }} }}\n"
    );
    check(&[], &[&accepted]);
}

/// A pattern that strict equality forbids is reported at its start (E172, #1403).
#[test]
fn patterns_not_comparable_are_reported_at_their_start() {
    let program = "import scala.language.strictEquality
enum Col { case R, G }
def f(x: Col) = x match { case Col.R => 1; case _ => 2 }
";
    check_codes(&[(program, &[(172, "Col.R")])]);
}

/// An `inline if` on a condition and an inline match with a guard that are no constants are errors at
/// the call (#1481).
#[test]
fn inline_conditions_that_are_not_constant() {
    let is = "inline def is(inline b: Boolean): String = inline if b then \"y\" else \"n\"\n";
    let guard = "inline def g(inline x: Int, y: Int): String = inline x match { case z if y > 1 => \"a\"; case _ => \"b\" }\n";
    check(
        &[
            (
                &format!("{is}def k = 2\nval a = is(k == 2)\n"),
                "Cannot reduce `inline if` because its condition is not a constant value",
            ),
            (
                &format!("{guard}def f(y: Int) = g(1, y)\n"),
                "cannot reduce the match: a guard is not a constant",
            ),
        ],
        &[&format!("{is}{guard}val a = is(1 == 1) + g(1, 2)\n")],
    );
}

/// A refined type is no class type to extend (E170, #937), directly or through an alias, unless
/// `modularity` is enabled.
#[test]
fn refined_types_are_no_parents() {
    let classes = "trait A { type T; def x = 1 }\ntype B = A { type T = Int }\n";
    let direct = format!("{classes}class C extends (A {{ def x: Int }})\n");
    let alias = format!("{classes}class C extends B;\n");
    check_codes(&[(&direct, &[(170, "(A {")]), (&alias, &[(170, "B;")])]);
    check(&[], &[&format!("import language.experimental.modularity\n{classes}class C extends B\n")]);
}

/// A result of a JDK method of a wrong type is a mismatch (E007, #706).
#[test]
fn results_of_jdk_methods_of_a_wrong_type() {
    check_codes(&[("def h(x: Thread): Int = x.getState\n", &[(7, "x.getState")])]);
}

/// A member of an experimental object is reported at the object (#700).
#[test]
fn uses_of_experimental_objects_are_reported_at_the_object() {
    let program = "import scala.annotation.experimental
@experimental class Marked
object Marked:
  def f: Int = 1
def use: Int = Marked.f
";
    let at = program.rfind("Marked");
    if universe().is_some() {
        assert_eq!(error_codes(program), [(None, at)]);
    }
}

/// An inline method of a trait that reads a protected member of its self type in another package has
/// no class for the accessor (#1287).
#[test]
fn protected_members_without_a_host_for_their_accessor() {
    let fact = "package a { class Fact { protected def factory: String = \"f\" } }\n";
    let program = |body: &str| format!("{fact}package b {{ trait Snip {{ outer: a.Fact => {body} }} }}\n");
    check(
        &[(
            &program("inline def direct(n: Int): String = outer.factory + n"),
            "illegal access to protected method factory in class Fact from trait Snip",
        )],
        &[&format!(
            "{fact}package b {{ class Sub extends a.Fact {{ outer => inline def direct = outer.factory }} }}\n"
        )],
    );
}

/// The bound of a type parameter reaches the variables of the calls in an argument through one or
/// two further type parameters and a selected member: an `Int` is no `String`.
#[test]
fn bounds_reach_variables_through_chains() {
    let program = |body: &str| {
        format!(
            "trait S {{ type St; def get: St }}
type W[T] = S {{ type St = T }}
def of[T](t: T): W[T] = new S {{ type St = T; def get: T = t }}
def shut(s: S): s.St = s.get
def id[T](t: T): T = t
def below[T <: String, U <: T](u: U): Int = u.length
def inList[T <: String, C <: List[T]](c: C): Int = c.head.length
def wide[T, U >: T](t: T): List[U] = List(t)
def len[T <: String](t: T): Int = t.length
{body}
"
        )
    };
    let bodies = [
        "val a = below(List(shut(of(id(V)))).head)",
        "val b = below(shut(of(shut(of(id(V))))))",
        "val c: List[String] = wide(List(shut(of(id(V)))).head)",
        "val d = inList(List(List(shut(of(id(V)))).head))",
        "val e = len(id(Option(shut(of(id(V)))).getOrElse(V)))",
    ];
    for body in bodies {
        let accepted = program(&body.replace('V', "\"a\""));
        check(&[(&program(&body.replace('V', "1")), "Required: ")], &[&accepted]);
    }
}

/// An upper bound reaches the variables ordered below through type members: an `Int` read twice from
/// keys is no `String`, nor a class it does not extend.
#[test]
fn bounds_reach_variables_below_through_members() {
    let program = |body: &str| {
        format!(
            "trait Key {{ type Out; def out: Out }}
type Aux[T] = Key {{ type Out = T }}
def key[T](t: T): Aux[T] = new Key {{ type Out = T; def out: T = t }}
def read(k: Key): k.Out = k.out
def id[T](t: T): T = t
def len[T <: CharSequence](t: T): Int = t.length
{body}
"
        )
    };
    let (list, bound) = (
        program("val l: List[String] = List(read(key(id(read(key(1))))))"),
        program("val n = len(read(key(id(read(key(1))))))"),
    );
    check(
        &[(&list, ".Out\nRequired: String"), (&bound, ".Out\nRequired: CharSequence")],
        &[
            &program("val l: List[String] = List(read(key(id(read(key(\"a\"))))))"),
            &program("val n = len(read(key(id(read(key(\"a\"))))))"),
        ],
    );
}
