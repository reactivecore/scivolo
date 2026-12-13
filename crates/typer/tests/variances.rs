//! Type parameters where their variance does not allow them are errors (dotty's
//! `VarianceChecker`).

mod snippet;

use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::dump;

const CASES: &[(&str, bool)] = &[
    ("class C[+A] { def pick[T](x: T, y: A): T = x }", true),
    ("class C[-A] { def f: A = ??? }", true),
    ("class C[+A] { var x: A = ??? }", true),
    ("class C[+A] { type T = A }", true),
    ("class C[+A] { def f[B <: A](b: B): Unit = () }", true),
    ("class C[+A] { class Inner(x: A) }", true),
    ("trait Inv[T]; class C[+A] extends Inv[A]", true),
    ("class C[+A] { def f: { def g(x: A): Unit } = ??? }", true),
    ("class C[-M](private val v: Array[M])", true),
    ("class C[+A] { private def p(a: A) = (); def q(o: C[Int]) = o.p(1) }", true),
    (
        "class C[+A](a: A) { private var c: A = a; def put[B >: A](b: B) = { val o: C[B] = this; o.c = b } }",
        true,
    ),
    ("type F[+X] = X => Int", true),
    ("type T = { type G[-X] <: Seq[X] }", true),
    ("type T = { type G[+X] = Array[X] }", true),
    ("object O { def f[T <: { type G[-X] >: List[X] }](t: T) = t }", true),
    ("object O { val w: { type G[-X] } = new { type G[-X] = List[X] } }", true),
    ("type T = { type G[+X, -Y, Z] <: (Y => X) | Array[Z] }", false),
    ("type T = { type G[X] = Array[X] }", false),
    ("object O { type K[X] = Int; class C[-A] { def g: List[K[A]] = Nil } }", true),
    ("object O { type Fn[X] = X => Int; class C[+A] { def f(k: Fn[A]): Int = 0 } }", false),
    ("class C[+A](a: A) { private var c: A = a; private def put(x: A) = c = x; def get: A = c }", false),
    ("class C[+A] { def lower[B >: A](b: B): List[B] = Nil; def fold[B](f: A => B): B = ??? }", false),
    ("class C[+A] { def f(x: A @annotation.unchecked.uncheckedVariance) = (); type T <: A }", false),
    ("class C[+A](a: A) { def f(): Unit = { def g(x: A) = (); class L { def h(y: A) = y } } }", false),
    ("case class C[+A](x: A, ys: List[A]); enum E[+A] { case S(x: A); case N }", false),
    ("class C[-A, +B](f: A => B) { def andThen[Z](g: B => Z): C[A, Z] = new C(a => g(f(a))) }", false),
];

#[test]
fn type_parameters_at_positions_their_variances_forbid_are_errors() {
    let Some(jars) = snippet::jars() else { return };
    let mut failures = Vec::new();
    for &(case, error) in CASES {
        let mut u = Universe::open(&jars).expect("the library");
        let actual = dump(&mut u, &SourceFile::new("case.scala", case), &[], false, true);
        if actual.contains("position in") != error {
            failures.push(format!("{case}: {}", actual.lines().last().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
