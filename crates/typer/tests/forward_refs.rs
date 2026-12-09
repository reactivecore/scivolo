//! Forward references in blocks that extend over a value definition are errors (dotty's
//! `ForwardDepChecks`).

mod snippet;

use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::dump;

const CASES: &[(&str, bool)] = &[
    ("def f = { val a = summon[Sh[Boolean]]; given Sh[Boolean] = new Sh[Boolean] {}; a }", true),
    ("def f = { val g = () => b; val b = 1; g() }", true),
    ("def f = { def h = b; val x = h; val b = 2; x }", true),
    ("def f = { lazy val a = b; val b = 1; a }", true),
    ("def f = { val b = 1; lazy val a = c; lazy val c = b; a }", false),
    ("def f = { def h: Int = g; def g = 1; h }", false),
    ("def f = { val a = 1; val b = a; b }", false),
    ("def f = { val x: Option[C] = None; class C; x }", false),
    ("def f = { val x = new C; class C; x }", true),
    ("def f = { class C { class D }; val x = new c.D; val c = new C; x }", true),
    ("def f = { class C { val v = 1 }; import c.v; val c = new C; v }", false),
    (
        "def f = { sealed trait K; def mk(k: K2): K = k; case class K1() extends K
         val m = summon[scala.deriving.Mirror.SumOf[K]]; case class K2() extends K; m }",
        true,
    ),
    (
        "def f = { sealed trait K; case class K1() extends K; case object K2 extends K
         val m = summon[scala.deriving.Mirror.SumOf[K]]; m }",
        false,
    ),
    (
        "def f = { sealed trait K; def mk(k: K2.type): K = k; case class K1() extends K
         val m = summon[scala.deriving.Mirror.SumOf[K]]; case object K2 extends K; m }",
        true,
    ),
    (
        "def f = { sealed trait K; def mk(k: K2[Int]): K = k; case class K1() extends K
         val m = summon[scala.deriving.Mirror.SumOf[K]]; case class K2[A]() extends K; m }",
        false,
    ),
    (
        "def f = { sealed trait K; object K; def mk(k: K2): K = k; case class K1() extends K
         val z = 1; case class K2() extends K; mk(K2()) }",
        true,
    ),
    (
        "def f = { sealed trait K; object K; def mk(k: K2.type): K = k; case class K1() extends K
         val z = 1; case object K2 extends K; mk(K2) }",
        true,
    ),
    (
        "def f = { sealed trait K; object K; def mk(k: K2): K = k; case class K1() extends K
         val z = 1; class K2 extends K; mk(K2()) }",
        false,
    ),
    (
        "def f = { sealed trait K; object K; def mk(k: K2[Int]): K = k; case class K1() extends K
         val z = 1; case class K2[A]() extends K; mk(K2()) }",
        false,
    ),
    (
        "def f = { sealed trait K; object K; def mk(k: K2): K = k; class K1 extends K
         val z = 1; case class K2() extends K; mk(K2()) }",
        false,
    ),
    (
        "def f = { sealed trait K; object K { def ordinal(x: K): Int = 7 }; case class K1() extends K
         val z = 1; case class K2() extends K; K.ordinal(K2()) }",
        false,
    ),
    (
        "trait B[T] { def ordinal(x: T): Int = 9 }
         def f = { sealed trait K; object K extends B[K]; case class K1() extends K
         val z = 1; case class K2() extends K; K.ordinal(K2()) }",
        false,
    ),
    (
        "def f = { sealed trait K; object K; case class K1() extends K
         val z = 1; case class K2() extends K; summon[scala.deriving.Mirror.SumOf[K]].ordinal(K2()) }",
        true,
    ),
    (
        "def f = { sealed trait K; object K { def ordinal(x: K, y: Int): Int = 7 }; case class K1() extends K
         val z = 1; case class K2() extends K; K.ordinal(K2(), 1) }",
        true,
    ),
];

#[test]
fn forward_references_over_values_are_errors() {
    let Some(jars) = snippet::jars() else { return };
    let mut failures = Vec::new();
    for &(case, error) in CASES {
        let mut u = Universe::open(&jars).expect("the library");
        let text = format!("trait Sh[T]\nobject O {{ {case} }}\n");
        let actual = dump(&mut u, &SourceFile::new("case.scala", text.as_str()), &[], false, true);
        if actual.contains("forward reference to") != error {
            failures.push(format!("{case}: {}", actual.lines().last().unwrap_or_default()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
