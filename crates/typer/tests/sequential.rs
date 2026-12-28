//! Units typed one after another in one universe, each seeing the objects of the ones before.

use std::path::{Path, PathBuf};
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::{Kind, Universe};
use typer::dump::{dump, library_jars};
use typer::{Fallback, Units};

fn universe() -> Option<Universe> {
    Some(Universe::open(&jars()?).expect("the library"))
}

/// The library's jars, none if one is missing outside CI.
fn jars() -> Option<Vec<PathBuf>> {
    let libs = std::env::var_os("SCIVOLO_LIBS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"));
    let jars = library_jars(&libs);
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    Some(jars)
}

fn type_unit(u: &mut Universe, units: &mut Units, name: &str, text: &str) -> Result<(), String> {
    type_unit_with(u, units, (name, text), &[])
}

fn type_unit_with(
    u: &mut Universe,
    units: &mut Units,
    (name, text): (&str, &str),
    options: &[&str],
) -> Result<(), String> {
    let source = SourceFile::new(name, text);
    let mut names = Names::default();
    let mut p = Parser::new(&source, &mut names, Config::from_options(options));
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).unit(root);
    assert!(!p.s.diags.has_errors(), "syntax errors in {name}");
    match units.type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), None) {
        Ok(_) => Ok(()),
        Err(Fallback::Unsupported { what, .. }) => Err(format!("unsupported {what}")),
        Err(Fallback::Errors(d)) => {
            let messages: Vec<&str> = d.unique().iter().map(|d| d.message.as_str()).collect();
            Err(format!("type errors {messages:?}"))
        }
    }
}

/// The type of member `member` of top-level object `object`.
fn member_type(u: &mut Universe, object: &str, member: &str) -> String {
    let root = u.root();
    let class = u.decl(root, &format!("{object}$")).expect("a lookup");
    let class = *class.iter().find(|&&c| u.symbol(c).kind == Kind::Class).expect("the module class");
    let found = u.decl(class, member).expect("a lookup");
    let t = u.info(found[0]);
    u.show(t)
}

/// Types `lines` in order as units `rs$line$N`, each importing the ones before.
fn type_lines(u: &mut Universe, lines: &[&str]) {
    let mut units = Units::default();
    for (i, line) in lines.iter().enumerate() {
        let imports: String = (1..=i).map(|n| format!("import rs$line${n}.{{given, *}}; ")).collect();
        let text = format!("object rs$line${} {{ {imports}{line} }}", i + 1);
        assert_eq!(type_unit(u, &mut units, "line.scala", &text), Ok(()), "{text}");
    }
}

#[test]
fn second_unit_imports_the_first() {
    let Some(mut u) = universe() else { return };
    type_lines(
        &mut u,
        &["val x = 1; def f(y: Int): Int = y + x; class C(val a: Int)", "val y = f(x) + new C(2).a"],
    );
    assert_eq!(member_type(&mut u, "rs$line$2", "y"), "scala.Int");
}

#[test]
fn long_argument_lists_of_constants() {
    let Some(mut u) = universe() else { return };
    let ints: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
    let strings: Vec<String> = (0..1000).map(|i| format!("\"s{i}\"")).collect();
    let line = format!("val xs = List({}); val ys = Seq({})", ints.join(", "), strings.join(", "));
    type_lines(&mut u, &[&line]);
    assert_eq!(member_type(&mut u, "rs$line$1", "xs"), "scala.collection.immutable.List[Int]");
    assert_eq!(member_type(&mut u, "rs$line$1", "ys"), "scala.collection.immutable.Seq[String]");
}

#[test]
fn classes_of_earlier_units() {
    let Some(mut u) = universe() else { return };
    type_lines(
        &mut u,
        &[
            "trait S; case class P(x: Int) extends S; class C(val a: Int)",
            "case class Q(y: Int) extends S; def h(s: S): Int = s match { case P(n) => n; case _ => 0 }",
            "val y = h(P(1)) + P(2).x + C(3).a + h(Q(4))",
        ],
    );
    assert_eq!(member_type(&mut u, "rs$line$3", "y"), "scala.Int");
}

/// A sealed class of an earlier REPL line is of another file (E112).
#[test]
fn sealed_classes_of_earlier_units_are_not_extended() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let sealed = "object rs$line$1 { sealed trait S; case class P(x: Int) extends S }";
    assert_eq!(type_unit(&mut u, &mut units, "line.scala", sealed), Ok(()));
    let extending = "object rs$line$2 { import rs$line$1.*; class Q extends S }";
    let got = type_unit(&mut u, &mut units, "line.scala", extending);
    let text = "Cannot extend sealed trait S in a different source file";
    assert!(got.as_ref().is_err_and(|e| e.contains(text)), "{got:?}");
}

#[test]
fn explicit_nulls_end_with_their_unit() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let flagged = &["-Yexplicit-nulls"];
    let first = "object rs$line$1 { val s: String | Null = null; def j = if s == null then \"a\" else null }";
    assert_eq!(type_unit_with(&mut u, &mut units, ("line.scala", first), flagged), Ok(()));
    let j = member_type(&mut u, "rs$line$1", "j");
    assert!(j.contains("Null"), "{j}");
    let plain = "object rs$line$2 { import rs$line$1.*; val t: String = null; val k = if true then \"a\" else null; val m = s.length + j.length }";
    assert_eq!(type_unit(&mut u, &mut units, "line.scala", plain), Ok(()));
    assert_eq!(member_type(&mut u, "rs$line$2", "k"), "String");
    let third = "object rs$line$3 { val x: String = null }";
    assert!(type_unit_with(&mut u, &mut units, ("line.scala", third), flagged).is_err());
    let java = "object rs$line$4 { val a = \"abc\".trim; val f = String.format(\"%s\", 1) }";
    assert_eq!(type_unit_with(&mut u, &mut units, ("line.scala", java), flagged), Ok(()));
    let a = member_type(&mut u, "rs$line$4", "a");
    assert!(a.contains('?'), "{a}");
    let plain_java = "object rs$line$5 { val b = \"abc\".trim }";
    assert_eq!(type_unit(&mut u, &mut units, "line.scala", plain_java), Ok(()));
    let b = member_type(&mut u, "rs$line$5", "b");
    assert!(!b.contains('?'), "{b}");
}

#[test]
fn mismatches_dotty_rejects_too_try_the_extension_under_explicit_nulls() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let texts = [
        "object E { def n(c: Class[?]) = c.getName.split('.').last }",
        "object S1 { inline val G = '/'; def f(s: String) = s.contains(G) }",
        "trait W1; class C1[Config, Res] { type EC[C, R] = Map[C, Map[W1, R]]; var last: EC[Config, Res] = Map.empty
           extension [C, R](c: EC[C, R]) def get(config: C, expr: Int)(using w: W1): Option[R] = None
           given W1 = new W1 {}
           def g(config: Config, expr: Int): Option[Res] = Option(1) match { case _ => this.last.get(config, expr) } }",
        "trait H2; trait S2; class T2 extends H2 with S2; class B2(x: T2 | Null) { def f(p: T2) = (p eq x) }",
    ];
    for t in texts {
        assert_eq!(type_unit_with(&mut u, &mut units, ("e.scala", t), &["-Yexplicit-nulls"]), Ok(()), "{t}");
    }
}

#[test]
fn flow_typed_variables_in_by_name_arguments() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let flagged = &["-Yexplicit-nulls"];
    let refused = Err("unsupported flow typing of a variable in a by-name argument".to_owned());
    let defs = "def b(n: => Int) = n; def g(s: String) = 1; def k(s: String | Null) = 1";
    let call = |i: usize, arg: &str| {
        format!(
            "object B{i} {{ {defs}; def f(s: String | Null) = {{ var x = s; b(if x != null then {arg} else 0) }} }}"
        )
    };
    for (i, arg) in ["g(x)", "x.length", "{ val y: String = x; 1 }"].iter().enumerate() {
        assert_eq!(type_unit_with(&mut u, &mut units, ("b.scala", &call(i, arg)), flagged), refused, "{arg}");
    }
    assert_eq!(type_unit_with(&mut u, &mut units, ("b.scala", &call(3, "k(x)")), flagged), Ok(()));
    let pair = "object B4 { def f(s: String | Null) = { var a, c: String | Null = s; a = \"a\"; a.length } }";
    assert!(type_unit_with(&mut u, &mut units, ("b.scala", pair), flagged).is_err());
}

#[test]
fn type_patterns_against_unions_of_related_classes_are_refused() {
    let Some(mut u) = universe() else { return };
    let text = "class Box[T](val v: T); object IntBox extends Box[Int](1); object O
        def f[T](u: Box[T] | IntBox.type): Any = u match { case b: Box[t] => b.v; case _ => 0 }";
    let text = text.replace("object O\n", "object O {\n") + " }";
    assert_eq!(
        type_unit_with(&mut u, &mut Units::default(), ("u.scala", &text), &[]),
        Err("unsupported type pattern against a union of related classes".to_owned())
    );
}

#[test]
fn refusals_of_completions_in_retracted_attempts_are_kept() {
    let Some(mut u) = universe() else { return };
    let text = "class Box[T](val v: T); object IntBox extends Box[Int](1)
        object O { def g = C().f(IntBox); class C {
        def f(u: Box[Int] | IntBox.type) = u match { case b: Box[t] => b.v; case _ => 0 } } }";
    assert_eq!(
        type_unit(&mut u, &mut Units::default(), "c.scala", text),
        Err("unsupported type pattern against a union of related classes".to_owned())
    );
}

#[test]
fn errors_of_completions_in_type_checked_code_are_kept() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.compiletime.testing.typeChecks
        object O { val ok = typeChecks(\"P.m\") }
        object P { def m = { val s: String = 1; s } }";
    let typed = type_unit(&mut u, &mut Units::default(), "c.scala", text);
    assert!(
        typed.as_ref().is_err_and(|e| e.starts_with("type errors") && e.contains("Required: String")),
        "{typed:?}"
    );
}

#[test]
fn errors_of_completions_of_definitions_in_type_checked_code_stay_in_it() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.compiletime.testing.typeCheckErrors
        object O { val errors = typeCheckErrors(\"val x: Missing = 1\") }";
    let typed = type_unit(&mut u, &mut Units::default(), "c.scala", text);
    assert!(typed.is_ok(), "{typed:?}");
}

#[test]
fn parent_self_type_errors_in_type_checked_code_stay_in_it() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.compiletime.testing.typeCheckErrors
        object O { val errors = typeCheckErrors(\"trait E[A <: E[A]] { self: A => }; class P extends E[P]; class Q extends E[P]\") }";
    let typed = type_unit(&mut u, &mut Units::default(), "c.scala", text);
    assert!(typed.is_ok(), "{typed:?}");
}

#[test]
fn overloads_ambiguous_with_an_apply_of_a_result() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let refused =
        Err("type errors [\"Ambiguous overload: more than one alternative matches the arguments\"]"
            .to_owned());
    let unit = |i: usize, apply: &str, empty: &str, arg: &str| {
        format!(
            "object A{i} {{ trait T[K] {{ {apply} }}; class M[K] extends T[K]; object M {{ {empty}; def empty(o: Any): String = \"\" }}; val v = M.empty({arg}) }}"
        )
    };
    let ambiguous = [
        ("def apply(k: Int) = 1", "def empty: M[Int] = new M", "5"),
        ("def apply(ks: List[K]) = 1", "def empty[K]: M[K] = new M", "List(1)"),
        ("def apply(k: K) = 1", "def empty[K <: Int]: M[K] = new M", "1"),
    ];
    for (i, (apply, empty, arg)) in ambiguous.iter().enumerate() {
        assert_eq!(type_unit(&mut u, &mut units, "a.scala", &unit(i, apply, empty, arg)), refused, "{empty}");
    }
    let picked = unit(3, "def apply(k: K) = 1", "def empty[K]: M[K] = new M", "1");
    assert_eq!(type_unit(&mut u, &mut units, "a.scala", &picked), Ok(()));
    assert_eq!(member_type(&mut u, "A3", "v"), "Predef.String");
}

#[test]
fn unit_after_a_failed_one() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let first = "object rs$line$1 { def f(xs: Int*): Int = xs.sum }";
    assert_eq!(type_unit(&mut u, &mut units, "line.scala", first), Ok(()));
    let failed = "object rs$line$2 { import rs$line$1.*; val s: String = f(1) }";
    assert!(type_unit(&mut u, &mut units, "line.scala", failed).is_err());
    let third = "object rs$line$3 { import rs$line$1.*; val y = f(1, 2) + f() }";
    assert_eq!(type_unit(&mut u, &mut units, "line.scala", third), Ok(()));
    assert_eq!(member_type(&mut u, "rs$line$3", "y"), "scala.Int");
}

#[test]
fn definition_left_incomplete_by_a_failed_unit() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let first = "object rs$line$1 { case class T(f: Int ?=> Int) { def g = 1 } }";
    assert_eq!(
        type_unit(&mut u, &mut units, "line.scala", first),
        Err("unsupported case class element of a context function type".into())
    );
    let second = "object rs$line$2 { import rs$line$1.*; def h(t: T) = t.g }";
    assert_eq!(
        type_unit(&mut u, &mut units, "line.scala", second),
        Err("unsupported definition left incomplete by a failed unit".into())
    );
}

#[test]
fn redefined_classes_and_forgotten_lines() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let lines = [
        "object rs$line$1 { class C { def f: Int = 1 }; val c = new C }",
        "object rs$line$2 { class C { def f: String = \"\" } }",
        "object rs$line$3 { import rs$line$1.c; import rs$line$2.C; val x = c.f + new C().f.length }",
    ];
    for line in lines {
        assert_eq!(type_unit(&mut u, &mut units, "line.scala", line), Ok(()), "{line}");
    }
    assert_eq!(member_type(&mut u, "rs$line$3", "x"), "scala.Int");
    units.forget(&mut u, "rs$line$2");
    let again = [
        "object rs$line$2 { class C { def f: Boolean = true } }",
        "object rs$line$4 { import rs$line$2.C; val y = new C().f }",
    ];
    for line in again {
        assert_eq!(type_unit(&mut u, &mut units, "line.scala", line), Ok(()), "{line}");
    }
    assert_eq!(member_type(&mut u, "rs$line$4", "y"), "scala.Boolean");
}

#[test]
fn aliases_completed_after_use() {
    let Some(mut u) = universe() else { return };
    let cases = [
        (
            "object A1 { class Box[T](t: T) { def get: T = t }; def g = b.get + 1; val b: B = new Box(1); type B = Box[Int] }",
            "A1",
            "g",
        ),
        ("object A2 { def f(p: P[Int]) = p._1 + 1; def g = f((1, 2)); type P[X] = (X, X) }", "A2", "g"),
        (
            "object A3 { def g = c.get + c.get; val c = new C; class C extends Base[E]; type E = Int; class Base[T] { def get: T = ??? } }",
            "A3",
            "g",
        ),
    ];
    for (text, object, member) in cases {
        assert_eq!(type_unit(&mut u, &mut Units::default(), "a.scala", text), Ok(()), "{text}");
        assert_eq!(member_type(&mut u, object, member), "scala.Int", "{text}");
    }
}

#[test]
fn deferred_members_of_earlier_units() {
    let Some(mut u) = universe() else { return };
    type_lines(&mut u, &["trait T { def a: Int; def b: Int = 1 }", "class C extends T { def a = 2 }"]);
    let root = u.root();
    let object = u.decl(root, "rs$line$1$").expect("a lookup");
    let object = *object.iter().find(|&&c| u.symbol(c).kind == Kind::Class).expect("the module class");
    let t = u.decl(object, "T").expect("a lookup")[0];
    let a = u.decl(t, "a").expect("a lookup")[0];
    let b = u.decl(t, "b").expect("a lookup")[0];
    assert!(u.is_deferred(a));
    assert!(!u.is_deferred(b));
    let line2 = u.decl(root, "rs$line$2$").expect("a lookup");
    let line2 = *line2.iter().find(|&&c| u.symbol(c).kind == Kind::Class).expect("the module class");
    let c = u.decl(line2, "C").expect("a lookup")[0];
    let c_a = u.decl(c, "a").expect("a lookup")[0];
    assert!(!u.is_deferred(c_a));
}

#[test]
fn transparent_inline_refusals() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let refusals = [
        (
            "object B { transparent inline def unapply(x: Int): Option[Int] = Some(x) }
             object C { def f(x: Int) = x match { case B(y) => y } }",
            "",
        ),
        (
            "object D { abstract class K { type T; val t: T }; class L extends K { type T = Int; val t = 1 }
             transparent inline def d(k: K, n: Int): k.T = k.t
             val r = d(n = 1, k = new L) }",
            "",
        ),
        (
            "object E { class K { type T = Int; val t: T = 1 }; transparent inline def d(k: K, n: Int): k.T = k.t
             val r = d(n = 1, k = new K) }",
            "",
        ),
        ("object rs$line$1 { transparent inline def e: Any = 1 }", ""),
        ("object rs$line$2 { import rs$line$1.*; val x = e }", "transparent inline method call"),
    ];
    for (text, what) in refusals {
        let expected = if what.is_empty() { Ok(()) } else { Err(format!("unsupported {what}")) };
        assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), expected, "{text}");
    }
}

#[test]
fn match_types_reduce_in_conformance() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let cases = [
        (
            "object M { type E[X] = X match { case String => Char; case Array[t] => t }
             def c[X](x: X): E[X] = ???; val s: Char = c(\"a\"); val i: Int = c(Array(1)) }",
            "",
        ),
        ("object N { val h: Int = (1, \"a\").head; val n: 2 = (1, \"a\").size }", ""),
        ("object O { val d: Tuple.Head[EmptyTuple] = ??? }", ""),
        (
            "object Z { trait T; type M[X] = X match { case (h *: t, T) => Int; case _ => String }
             val s: M[(Tuple, Option[Int] & T)] = \"x\" }",
            "",
        ),
        (
            "object S { class C[-T]; type G[X] = X match { case C[List[t]] => t } }",
            "match type pattern outside the subset",
        ),
        (
            "object Q3 { class A; class B extends A; class C extends A
             type F[X, Y] <: A = X match { case Int => Y match { case Int => B; case _ => C }; case _ => B }
             def a[Y](f: F[Int, Y]): A = f; def bc[Y](f: F[Int, Y]): B | C = f }",
            "",
        ),
    ];
    for (text, what) in cases {
        let expected = if what.is_empty() { Ok(()) } else { Err(format!("unsupported {what}")) };
        assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), expected, "{text}");
    }
    let text =
        "object P { type M[X] = X match { case Array[t] => t => Unit }; def f[X](m: M[X]): Any => Unit = m }";
    let mismatch = "type errors [\"Found:    (m : P.M[X])\\nRequired: Any => Unit\"]";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Err(mismatch.to_owned()));
    let text = "object R { val b: scala.compiletime.ops.any.==[1, 1L] = false }";
    let mismatch = "type errors [\"Found:    (false : Boolean)\\nRequired: (true : Boolean)\"]";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Err(mismatch.into()));
    let text = "object T { type M[X] <: F = X match { case Int => String }; type F = Undefined }";
    let typed = type_unit(&mut u, &mut units, "t.scala", text);
    assert_eq!(typed, Err("type errors [\"Not found: type Undefined\"]".into()));
    let outside = [
        ("object Q { type M[X] <: Int = X match { case Int => String } }", "Int"),
        (
            "object Q2 { class A; class B extends A; type F[X, Y] <: A = X match {
             case Int => Y match { case Int => B; case _ => String }; case _ => B } }",
            "Q2.A",
        ),
    ];
    for (text, required) in outside {
        let typed = type_unit(&mut u, &mut units, "t.scala", text);
        assert_eq!(
            typed,
            Err(format!("type errors [\"Found:    String\\nRequired: {required}\"]")),
            "{text}"
        );
    }
}

/// A ground match type whose cases are all disjoint from its scrutinee stays unreduced, as dotty
/// keeps it with warning E184, and a given for it is found (#782).
#[test]
fn ground_match_types_matching_no_case_stay_unreduced() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let text = "trait TC[A] { def name: String }
     type M[X] = X match { case Int => String }
     object M { given [X]: TC[M[X]] with { def name = \"from M\" } }
     object N { def test: String = summon[TC[M[Boolean]]].name }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Ok(()));
}

/// Sealed classes are disjoint from a class when all their children are (dotty's `decompose`, cut
/// from dotty's tests/neg i23552): not with a child extending both, a local child or an enum case
/// with a mixin; a child found after the children were used is dotty's error.
#[test]
fn sealed_classes_decompose_in_disjointness() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let m = "type M[N] = N match { case Z => Int; case S[n] => String }; def d[N]: M[S[N]] = \"a\"";
    let compiles = [
        format!("object G1 {{ sealed trait Z; sealed trait S[n]; {m} }}"),
        format!("object G2 {{ trait Z; sealed trait S[n]; {m} }}"),
        format!("object G3 {{ sealed trait Z; class Zc extends Z; sealed trait S[n]; {m} }}"),
        format!(
            "object G4 {{ sealed trait Z; final class Z1 extends Z; case object Z2 extends Z; sealed trait S[n]; {m} }}"
        ),
        "object G5 { trait X; type F[T] = T match { case X => Int; case Option[a] => String }
         val v: F[Option[Int]] = \"option\" }"
            .to_string(),
        "object G6 { enum Color { case Red, Green; case Mix(a: Int) }; trait X
         type F[T] = T match { case X => Int; case Color => String }; def f[T <: Color]: F[T] = \"c\" }"
            .to_string(),
        "object G7 { type M[X] = X match { case IndexedSeq[a] => a; case _ => String }
         val s: M[List[Int]] = \"list\"; val l: List[M[List[Int]]] = List[String](\"a\") }"
            .to_string(),
    ];
    for text in &compiles {
        assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Ok(()), "{text}");
    }
    let rejected = [
        format!("object R1 {{ sealed trait Z; sealed trait S[n]; case class ZS() extends Z, S[Int]; {m} }}"),
        format!(
            "object R2 {{ sealed trait Z; sealed trait S[n]; def l(): Any = {{ class L extends Z, S[Int]; new L }}; {m} }}"
        ),
        "object R3 { trait X; enum Color { case Red extends Color with X; case Green }
         type F[T] = T match { case X => Int; case Color => String }; def f[T <: Color]: F[T] = \"c\" }"
            .to_string(),
        format!(
            "object R4 {{ sealed trait Z; sealed trait S[n]; {m}; object O {{ class Zc extends Z, S[Int] }} }}"
        ),
        format!(
            "object R5 {{ sealed trait Z; sealed trait S[n]; {m}; object O {{ case object Sc extends S[Int] }} }}"
        ),
    ];
    let mut errors = Vec::new();
    for text in &rejected {
        let typed = type_unit(&mut u, &mut units, "t.scala", text);
        assert!(typed.as_ref().is_err_and(|e| e.starts_with("type errors")), "{text}: {typed:?}");
        errors.push(typed.unwrap_err());
    }
    assert!(errors[3].contains("children of trait S were already queried before class Zc"), "{}", errors[3]);
    assert!(
        errors[4].contains("children of trait S were already queried before object Sc was"),
        "{}",
        errors[4]
    );
}

/// A sum mirror sees the children of a sealed class found so far, in the order of their
/// definitions, and a child found after it is dotty's error, also in a block (#788).
#[test]
fn sum_mirrors_query_the_children_found_so_far() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let ok = "import scala.deriving.Mirror
     object H1 { sealed trait S; object O1 { case class A() extends S }; case class B() extends S
       object S { case object C extends S }; val m = summon[Mirror.SumOf[S]]
       val labels = summon[m.MirroredElemLabels =:= (\"A\", \"B\", \"C\")] }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", ok), Ok(()));
    let rejected = [
        (
            "object H2 { sealed trait Z; val m = summon[Mirror.SumOf[Z]]; object O { case class Zc() extends Z } }",
            "Z",
            "Zc",
        ),
        (
            "object H3 { sealed trait S; case class B() extends S; val m = summon[Mirror.SumOf[S]]
             object O1 { case class A() extends S } }",
            "S",
            "A",
        ),
        (
            "object U4 { val m = summon[Mirror.SumOf[H4.S]] }
             object H4 { sealed trait S; case class B() extends S; object O1 { case class A() extends S } }",
            "S",
            "A",
        ),
        (
            "object H5 { def f(): Int = { sealed trait L; case class L1() extends L
             val m = summon[Mirror.SumOf[L]]; case class L2() extends L; m.ordinal(L2()) } }",
            "L",
            "L2",
        ),
    ];
    for (body, parent, child) in rejected {
        let text = format!("import scala.deriving.Mirror\n{body}");
        let error = type_unit(&mut u, &mut units, "t.scala", &text).expect_err(body);
        let late = format!("children of trait {parent} were already queried before class {child} was");
        assert!(error.contains(&late), "{body}: {error}");
    }
}

/// Named patterns selecting from the match type a generic `unapply` gives are refused: dotty
/// reduces it before inferring the `unapply`'s type arguments (dotty's tests/neg i23552).
#[test]
fn named_patterns_of_a_generic_match_type_get_are_refused() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let text = "import NamedTuple.AnyNamedTuple
     sealed trait Z; sealed trait S[n]
     type TupleList[+A, N] <: AnyNamedTuple = N match {
       case Z => NamedTuple.Empty; case S[n] => (head: A, tail: TupleList[A, n]) }
     sealed trait Vect[+A, N] { def toTupleList: TupleList[A, N] }
     object Foo { def unapply[A, N](as: Vect[A, N]): Some[TupleList[A, N]] = Some(as.toTupleList) }
     object T { def f(v: Vect[Int, S[S[Z]]]) = v match { case Foo(head = h, tail = t) => h } }";
    let typed = type_unit(&mut u, &mut units, "t.scala", text);
    assert_eq!(typed, Err("unsupported named patterns selecting from a match type".into()));
}

/// A list against a polymorphic function type stays an error; dotty's tests/neg tate, whose
/// wildcard is captured as `bound.B` within its parameter's bound `U`, gets only dotty's bounds
/// error.
#[test]
fn mismatches_get_dotty_errors() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let list = "object G6 { val f: PolyFunction { def apply[T](x: T): T } = List(1) }";
    let typed = type_unit(&mut u, &mut units, "t.scala", list);
    assert!(typed.as_ref().is_err_and(|e| e.starts_with("type errors")), "{typed:?}");
    let tate =
        "object G4 { trait Bound[A, B <: A]; trait Bind[A] { def bad[B <: A](bound: Bound[A, B], b: B) = b }
         def coerce[T, U](t: T): U = { lazy val bound: Bound[U, ? >: T] = ???
           def bind = new Bind[U] {}; bind.bad(bound, t) } }";
    let typed = type_unit(&mut u, &mut units, "t.scala", tate);
    let bounds = "Type argument  >: T does not overlap with upper bound U";
    assert!(typed.as_ref().is_err_and(|e| e.contains(bounds) && !e.contains("conform")), "{typed:?}");
}

/// A type member of a path of an intersection only one side of which refines it meets both
/// infos, as `vi.A` of `vi: IntV & c.type` with `Int | R .. Int & R` (dotty's tests/neg i8861
/// cut); a closure result variable bounded by such a member of a parameter, `R >: x.A`, is
/// instantiated when the closure is typed (dotty's `instantiateDependent`), so a later
/// argument `y => "s"` does not conform to `Int & M`; one bounded by a parameter's singleton
/// type, `R >: y.type`, stays open.
#[test]
fn members_of_intersection_paths_meet_a_refinement() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let ok = "object J1 { sealed trait C { s => type A; def visit[R](int: IntV & s.type => R, str: StrV & s.type => R): R }
         final class IntV extends C { s => type A = Int; val i: Int = 42
           def visit[R](int: IntV & s.type => R, str: StrV & s.type => R): R = int(this) }
         final class StrV extends C { s => type A = String; val t: String = \"hello\"
           def visit[R](int: IntV & s.type => R, str: StrV & s.type => R): R = str(this) }
         def ok[R](c: C { type A = R }): R = c.visit[R](int = vi => vi.i : vi.A, str = vs => vs.t : vs.A) }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", ok), Ok(()));
    let fixed = "object J2 { trait C { type A; val a: A }; trait D extends C { type A = Int }
         def g[R](c: C)(a: D & c.type => R, b: Int => R): R = b(1)
         def h[M](c: C { type A = M }) = g(c)(x => (x.a: x.A), y => \"s\") }";
    let typed = type_unit(&mut u, &mut units, "t.scala", fixed);
    assert!(typed.as_ref().is_err_and(|e| e.starts_with("type errors")), "{typed:?}");
    let widened = "object J3 { def f[R](a: Int => R, b: Int => R): R = a(1)
         def g[R](a: (=> Int) => R, b: Int => R): R = b(1)
         def p = f(y => y, _ => \"s\"); def q = g(z => z, _ => \"s\") }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", widened), Ok(()));
}

/// A closure result variable bounded by a type its avoidance absorbs stays open (dotty's
/// `lo | bound` in `valOrDefDefSig` before `instantiateDependent`): `C >: Raw[body.R]` directly,
/// through `Some.apply`'s instantiated variable, and the `Either.fold` of tapir's
/// `internal/package.scala` whose other branch needs an implicit conversion; `C >: l.T` with
/// `T >: Int <: AnyVal`, absorbed by `AnyVal` (#829).
#[test]
fn closure_results_absorbed_by_their_avoidance_stay_open() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let member = "object G { trait L { type T >: Int <: AnyVal; val t: T }
         def q(e: Either[L, String]) = e.fold(l => l.t, s => s) }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", member), Ok(()));
    let text = "object F { trait Raw[R]; trait Out[T]
         case class Body[R, T](bodyType: Raw[R]) extends Out[T]
         case class Stream[BS, T](s: BS) extends Out[T]
         implicit class RichOut(o: Out[?]) { def bodyType: Option[Raw[?]] = None }
         def direct(e: Either[Body[?, Int], Int]): Any = e.fold(body => body.bodyType, s => (s: Any))
         def wrapped(e: Either[Body[?, Int], Int]): Any = e.fold(body => Some(body.bodyType), s => (s: Any))
         def types(variants: List[Either[Body[?, Int], Stream[?, Int]]]): Vector[Raw[?]] =
           variants.flatMap(_.fold(body => Some(body.bodyType), _.bodyType)).toVector }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Ok(()));
}

/// A dependent function type whose result is a type member only a refinement of its parameter's
/// type declares approximates that result by the member's bounds (#815).
#[test]
fn dependent_function_types_with_refined_member_results() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let text = "object K { trait QCtx { type Expr[+T] }
         def s6[T](using qctx0: QCtx)(x: (qctx: QCtx { type E >: qctx0.Expr[T] }) => qctx.E): T = ??? }";
    assert_eq!(type_unit(&mut u, &mut units, "t.scala", text), Ok(()));
}

/// A wildcard captured on a path is bounded by its parameter's bound that is another class type
/// parameter, as `p.B <: p.A` of `p: Pair[?, ?]`, also a contravariant one, as `c.X <: String` of
/// `c: C[String, ?]` for `C[H, -X <: H]`; wildcards of two paths stay distinct.
#[test]
fn wildcards_captured_on_paths_keep_parameter_bounds() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let text = "object W { class Pair[A, B <: A](val a: A, val b: B) { def setA(x: A): Unit = () }
        def same(p: Pair[?, ?]): Unit = p.setA(p.b)
        class C[H, -X <: H](val fun: X => Unit)
        def mk[A](f: A => Unit)(g: A => Int): Int = 0
        def len(c: C[String, ?]): Int = mk(c.fun)(a => a.length) }";
    let typed = type_unit(&mut u, &mut units, "w.scala", text);
    assert!(typed.is_ok(), "{typed:?}");
    let mix = "object W2 { class Pair[A, B <: A](val a: A, val b: B) { def setA(x: A): Unit = () }
        def mix(p: Pair[?, ?], q: Pair[?, ?]): Unit = p.setA(q.b) }";
    let typed = type_unit(&mut u, &mut units, "w2.scala", mix);
    assert!(typed.as_ref().is_err_and(|e| e.starts_with("type errors")), "{typed:?}");
}

/// A method value of a dependent method applied to a path-less argument takes a parameter of the
/// argument's skolem, `(?1 : A)`, which a value of `Nothing & A` approximates; a lifted argument
/// is avoided as `Nothing` (cut from dotty's tests/neg i2142).
#[test]
fn method_values_of_dependent_methods_take_skolem_parameters() {
    let Some(mut u) = universe() else { return };
    let text = "object G3 { class A; def mk(): A = new A()
        def g(x: A)(y: x.type) = (); def k(x: A)(y: x.type, z: Int) = 1
        val x0 = g(new A()); val x1 = g(mk()); val x2 = k(new A()) }";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "g.scala", text), Ok(()));
    assert_eq!(member_type(&mut u, "G3", "x0"), "Function1[Nothing & G3$.this.A, Unit]");
    assert_eq!(member_type(&mut u, "G3", "x1"), "Function1[Nothing, Unit]");
    assert_eq!(member_type(&mut u, "G3", "x2"), "Function2[Nothing & G3$.this.A, scala.Int, Int]");
}

/// A method value whose parameter type is a member selected on a path-less argument takes
/// `Nothing &` the member's upper bound where its lower bound is `Nothing`, else that lower bound.
#[test]
fn method_values_of_members_of_skolems_keep_upper_bounds() {
    let Some(mut u) = universe() else { return };
    let text = "object G5 { class A { class C; type T; type L >: Int; type U <: String }
        def gc(x: A)(y: x.C) = 1; def gt(x: A)(y: x.T) = 2
        def gl(x: A)(y: x.L) = 3; def gu(x: A)(y: x.U) = 4
        val c0 = gc(new A()); val t0 = gt(new A()); val l0 = gl(new A()); val u0 = gu(new A()) }";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "g5.scala", text), Ok(()));
    let types = ["c0", "t0", "l0", "u0"].map(|m| member_type(&mut u, "G5", m));
    assert_eq!(types[0], "Function1[Nothing & G5$.this.A.C, Int]");
    assert_eq!(types[1], "Function1[Nothing & Any, Int]");
    assert_eq!(types[2], "Function1[scala.Int, Int]");
    assert_eq!(types[3], "Function1[Nothing & Predef.String, Int]");
}

/// A closure whose result is not dependent conforms to a dependent function type when the
/// result's member selected from the parameter has the closure's result as its lower bound, for
/// a context closure with an open type variable (cut from dotty's tests/neg
/// scoped-quoted-expr-proto) and a plain one.
#[test]
fn closures_conform_to_dependent_function_types_through_parameter_members() {
    let Some(mut u) = universe() else { return };
    let mut units = Units::default();
    let programs = [
        "object G5 { trait QCtx { type Expr[+T] }
         def q[T](x: T)(using qctx: QCtx): qctx.Expr[T] = ???
         def s[T](using qctx0: QCtx)(x: (qctx: QCtx { type Expr[+T] >: qctx0.Expr[T] }) ?=> qctx.Expr[T]): T = ???
         def pow(using qctx: QCtx)(x: qctx.Expr[Double]): qctx.Expr[Double] = q{ s{x} * 2.0 } }",
        "object G7 { trait QCtx { type Expr[+T] }
         def u(using qctx: QCtx)(x: qctx.Expr[Double]): (q: QCtx { type Expr[+T] >: qctx.Expr[T] }) => q.Expr[Double] =
           val f: QCtx { type Expr[+T] >: qctx.Expr[T] } => qctx.Expr[Double] = q => x
           f }",
    ];
    for text in programs {
        let typed = type_unit(&mut u, &mut units, "t.scala", text);
        assert_eq!(typed, Ok(()), "{text}");
    }
}

#[test]
fn a_pattern_bound_constructor_applied_is_not_any() {
    let Some(mut u) = universe() else { return };
    let text = "object H { sealed trait L[E[_, _], R]; case class Ap[E[_, _], A, B]() extends L[E, E[A, B]]
        def t[Exp[_, _], T](x: L[Exp, T]): T = x match { case ap: Ap[e, a, b] => val z: e[a, b] = 42; z } }";
    let typed = type_unit(&mut u, &mut Units::default(), "h.scala", text);
    assert_eq!(typed, Err("unsupported adaptation dotty may make".into()), "upstream-bugs.md, 22");
}

#[test]
fn implicit_results_referring_to_their_parameters_leave_open_types() {
    let Some(mut u) = universe() else { return };
    let text = "trait Fo { type T }; object Fo { implicit val f: Fo { type T = Int } = new Fo { type T = Int } }
        object D { def g(implicit x: Fo): x.T = ???; def h[A](o: Option[A]): Option[A] = o; val o = h(Some(g)) }";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "d.scala", text), Ok(()));
    assert_eq!(member_type(&mut u, "D", "o"), "scala.Option[scala.Int]");
}

#[test]
fn members_narrowed_by_anonymous_classes_and_setters_of_imported_getters() {
    let Some(mut u) = universe() else { return };
    let text = "trait P; class U extends P { def uid = 7 }; trait A { def o: P; def p(): P; val q: P }
        object D { val a = new A { def o: U = new U; def p(): U = new U; val q: U = new U }; val n = a.o.uid + a.p().uid + a.q.uid }
        object Sx { def x = 1; def x_=(v: Int) = () }
        object Sy { import Sx.x; def f() = { def x_=(v: Int) = (); x = 2 } }";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "d.scala", text), Ok(()));
    assert_eq!(member_type(&mut u, "D", "n"), "scala.Int");
}

/// Whether typing `text` as a unit after `before` types it or leaves the unresolved `c` to the
/// fallback.
fn finds_toplevel(before: &[&str], text: &str) -> bool {
    let Some(mut u) = universe() else { return true };
    let mut units = Units::default();
    for (i, b) in before.iter().enumerate() {
        assert_eq!(type_unit(&mut u, &mut units, &format!("before{i}.scala"), b), Ok(()), "{b}");
    }
    let outcome = type_unit(&mut u, &mut units, "main.scala", text);
    matches!(&outcome, Ok(())) || matches!(&outcome, Err(e) if e.as_str() == "unsupported unresolved name c")
}

#[test]
fn toplevel_definitions_used_in_an_object() {
    let main = "object Main:\n  def main(args: Array[String]) =\n    val y = c\n";
    assert!(finds_toplevel(&[], &format!("val c = 1\n\n{main}")));
    assert!(finds_toplevel(&[], &format!("{main}\nval c = 1\n")));
    assert!(finds_toplevel(&[], &format!("{main}\ndef c = 1\n")));
    assert!(finds_toplevel(&["val c = 1\n"], main));
}

/// The outcome of typing `text` with errors taking precedence over unsupported constructs.
fn errors_first(text: &str) -> Result<(), String> {
    let Some(mut u) = universe() else { return Ok(()) };
    type_unit(&mut u, &mut Units::errors_first(), "main.scala", text)
}

#[test]
fn overrides_with_incompatible_types() {
    let Some(_) = universe() else { return };
    let incompatible = [
        "class A { def y: Option[Int] = None }\nclass B extends A { override def y: String = \"\" }\n",
        "class A { val y: Int = 1 }\nclass B extends A { override val y: String = \"\" }\n",
        "abstract class A { def y: Int }\nclass B extends A { def y: String = \"\" }\n",
        "class A[T] { def y: List[T] = Nil }\nclass B extends A[Int] { override def y: List[String] = Nil }\n",
        "class A { type T <: Int }\nclass B extends A { type T = String }\n",
        "class A { type T >: String }\nclass B extends A { type T = Int }\n",
        "class A { def y[X](x: X): X = x }\nclass B extends A { override def y[Z](x: Z): Int = 1 }\n",
        "trait T { def y: Int }\ntrait U extends T { def y: String }\n",
        "class A { def y(x: Int): Int = x }\nclass B extends A { override def y(x: Int): String = \"\" }\n",
        "class T { type This[X] <: T }\nclass A { def p(t: T): t.This[String] = ??? }\nclass B extends A { override def p(t: T): t.This[Int] = ??? }\n",
        "class P { type T }\nobject Z extends P\nclass A { def f(x: P): x.T = ??? }\nclass B extends A { override def f(y: P): Z.T = ??? }\n",
        "class P { type T }\nclass A { def f(x: P, y: P): x.T = ??? }\nclass B extends A { override def f(x: P, y: P): y.T = ??? }\n",
        "class P\nobject Z extends P\nclass A { def f(x: P): x.type = x }\nclass B extends A { override def f(y: P): Z.type = Z }\n",
        "class T { type This[X] <: T }\nclass A { def p(t: T)(u: T): t.This[String] = ??? }\nclass B extends A { override def p(t: T)(u: T): u.This[String] = ??? }\n",
    ];
    for text in incompatible {
        let got = errors_first(text).expect_err(text);
        assert!(got.contains("has incompatible type"), "{text}: {got}");
    }
    let inherited = [
        "abstract class A { def y: Int }\ntrait T { def y: String = \"\" }\nclass B extends A with T\n",
        "trait T { def y: Int }\ntrait U { def y: String }\nabstract class B extends T with U\n",
        "abstract class X extends ThreadLocal[Int] with java.util.function.Supplier[String]\n",
    ];
    for text in inherited {
        let got = errors_first(text).expect_err(text);
        assert!(got.starts_with("type errors") && got.contains("has incompatible type"), "{text}: {got}");
    }
    let compatible = [
        "class A { def y: Any = 1 }\nclass B extends A { override def y: String = \"\" }\n",
        "class L extends java.util.LinkedList[Int] with java.util.Deque[Int]\n",
        "trait N { type Zero <: Nat; type Nat; trait ZeroOpt { type Refined = Zero } }\nobject C extends N { trait NatClass; case object ZeroObj extends NatClass with ZeroOpt { type Refined = this.type }; type Nat = NatClass; type Zero = ZeroObj.type }\n",
        "abstract class M extends java.util.AbstractMap[Int, Int] with java.util.NavigableMap[Int, Int]\n",
        "trait N { type Nat; trait Opt { def get: Nat } }\nobject C extends N { class S extends Opt { def get: NC = ??? }; trait NC; type Nat = NC }\n",
        "trait AddRemove { type TNode <: NodeImpl; trait NodeImpl }\nclass Linked extends AddRemove { type TNode = Node; class Node extends super.NodeImpl }\n",
        "class A { def s[B >: Int](b: B): B = b }\nclass C extends A { override def s[B >: Int](b: B): Int = 1 }\n",
        "trait T { type B; def b: B }\ntrait U { type B = Int }\nclass C extends T with U { def b: B = 1 }\n",
        "trait T { def y: Any }\ntrait U { def y: String }\nabstract class B extends T with U\n",
        "trait T { type X <: Int }\ntrait U { type X <: String }\nabstract class B extends T with U\n",
        "trait T { def y: Int }\ntrait U { def y: String }\nabstract class B extends T with U { def y: Nothing }\n",
        "class A[T] { def y: Option[T] = None }\nclass B extends A[Int] { override def y: Some[Int] = Some(1) }\n",
        "class A { type T <: AnyVal }\nclass B extends A { type T = Int }\n",
        "abstract class A { type T <: Seq[Int] }\nabstract class B extends A { type T <: List[Int] }\n",
        "class B { override def toString: String = \"\" }\nclass C extends Thread { override def run(): Unit = () }\n",
        "class D extends java.util.AbstractList[Int] { def get(i: Int): Int = 1; def size = 0 }\n",
        "class A { def y[X](x: X): List[X] = Nil }\nclass B extends A { override def y[Z](x: Z): List[Z] = Nil }\n",
        "class A { def self: A = this }\nclass B extends A { override def self: this.type = this }\n",
        "class T { type This[X] <: T }\nobject O { type S = String }\nclass A { def p(t: T): t.This[String] = ??? }\nclass B extends A { override def p(t: T): t.This[O.S] = ??? }\n",
        "class T { type This[X] <: T }\nclass A { def p[X](t: T): t.This[X] = ??? }\nclass B extends A { override def p[Y](t: T): t.This[Y] = ??? }\n",
        "class P { type T <: AnyRef }\nclass A { def f(x: P): AnyRef = ??? }\nclass B extends A { override def f(y: P): y.T = ??? }\n",
        "abstract class A { type T; def t: T }\nclass B extends A { type T = Int; def t: Int = 1 }\n",
        "trait T { def y: AnyRef }\nclass B extends T { def y = \"s\" }\n",
        "abstract class A { def y: Int }\ntrait T extends A { def y: Int = 2 }\nclass B extends A with T\n",
        "trait T[+X] { def get: X }\nclass B extends T[String] { def get = \"\" }\n",
        "class A { def f: Int = 1 }\nclass B extends A { override def f: Nothing = ??? }\n",
        "class C extends java.util.Comparator[String] { def compare(a: String, b: String): Int = 0 }\n",
        "class A extends Iterator[Int] { def hasNext = false; def next() = 1 }\n",
        "class E extends Exception { override def getMessage(): String = \"\" }\n",
        "class A[T] { def y(x: T): T = x }\nclass B extends A[String] { override def y(x: String): String = x }\n",
        "class P { type T }\nclass A { def f(p: P): p.T = ??? }\nclass B extends A { override def f(q: P): q.T = ??? }\n",
        "class A { def f(x: Int)(using s: String): Int = 1 }\nclass B extends A { override def f(x: Int)(using t: String): Int = 2 }\n",
        "trait A { def productElementName(n: Int): String = \"\" }\ncase class X(a: Int) extends A\n",
        "import scala.annotation.targetName\ntrait T { def f(x: => String): Int; @targetName(\"f2\") def f(x: => Int): Int }\nclass C { def f(x: => String): Int = 1; @targetName(\"f2\") def f(x: => Int): Int = x }\nobject B extends C, T\n",
    ];
    for text in compatible {
        assert_eq!(errors_first(text), Ok(()), "{text}");
    }
}

#[test]
fn annotated_class_prefixes_are_paths_or_refused() {
    let Some(_) = universe() else { return };
    let inner = "class T { class C }\nval t = new T\nvar v = t\ndef d = t\n";
    for path in ["new (t.type @unchecked)#C", "null: (t.type @unchecked)#C", "null: (T @unchecked)#C"] {
        let text = format!("{inner}val x = {path}\n");
        assert_eq!(errors_first(&text), Ok(()), "{text}");
    }
    let refused = [
        ("new (v.type @unchecked)#C", "singleton type of an unstable reference"),
        ("new (d.type @unchecked)#C", "singleton type of an unstable reference"),
        ("new (T @unchecked)#C", "new with an unstable prefix"),
    ];
    for (path, what) in refused {
        let text = format!("{inner}val x = {path}\n");
        assert_eq!(errors_first(&text), Err(format!("unsupported {what}")), "{text}");
    }
}

#[test]
fn no_false_errors_behind_unsupported_constructs() {
    let Some(_) = universe() else { return };
    let cases = [
        (
            "class C:\n  class D\nclass Baz:\n  val c = new C\n  export c.*\nobject M:\n  val d = Baz().D()\n",
            "new with an unstable prefix",
        ),
        (
            "package q\nobject I:\n  class P(x: Int)\nobject P:\n  def apply(x: Int) = 0\nobject M:\n  export I.P\n  val p = P(1)\n",
            "constructor proxy shadowing a term",
        ),
        (
            "trait B\nclass A { self: B => }\nobject M:\n  val a = new A()\n",
            "new of a class not conforming to its self type",
        ),
        (
            "object M:\n  type F[X] = X match\n    case Int => String\n  def f[T](x: Any) = x match\n    case y: F[T] => y\n",
            "type pattern needing a type test or type binding",
        ),
        (
            "class C:\n  val n = 1\nobject C:\n  extension (c: C) def n(i: Int) = i\nobject M:\n  val x = (new C).n(1)\n",
            "application of a non-method",
        ),
    ];
    for (text, what) in cases {
        assert_eq!(errors_first(text), Err(format!("unsupported {what}")), "{text}");
    }
    let otherwise_supplied = [
        "class C:\n  val n = 1\nclass D:\n  def n(i: Int) = i\nimplicit def toD(c: C): D = new D\nobject M:\n  val x = (new C).n(1)\n",
        "class C:\n  val n = 1\nextension (c: C) def n(i: Int) = i\nobject M:\n  val x = (new C).n(1)\n",
        "class C\nobject C:\n  extension (c: C) def apply(i: Int) = i\nobject M:\n  val c = new C\n  val x = c(1)\n",
    ];
    for text in otherwise_supplied {
        assert_eq!(errors_first(text), Ok(()), "{text}");
    }
    let unimplemented = [
        "abstract class A { def f: Int }\nclass C extends A\n",
        "class A { def f = 1 }\nabstract class B extends A { def f: Int }\nclass C extends B\n",
        "trait A { def f(x: Int): Int }\nclass C extends A { def f(x: String) = 1 }\n",
        "trait A { def a$$super$f: Int }\nclass C extends A\n",
    ];
    for text in unimplemented {
        let got = errors_first(text).expect_err(text);
        assert!(got.contains("class C needs to be abstract"), "{text}: {got}");
    }
    let empty_package = "object I:\n  class P(x: Int)\nobject P:\n  def apply(x: Int) = 0\nobject M:\n  export I.P\n  val p = P(1)\n";
    assert_eq!(errors_first(empty_package), Ok(()));
    let applyless = "package p\nclass Record(val k: String) { def c = Record(\"a\") }\n";
    assert_eq!(errors_first(applyless), Ok(()));
    assert_eq!(errors_first("object M:\n  val x = y\n"), Err("type errors [\"Not found: y\"]".into()));
    let selfless = "trait B\ntrait A { self: B => }\nclass C extends A\n";
    let illegal =
        "illegal inheritance: self type C of class C does not conform to self type B\\nof parent trait A";
    assert_eq!(errors_first(selfless), Err(format!("type errors [\"{illegal}\"]")));
    let trait_ = "trait B\ntrait A { self: B => }\ntrait A2 extends A\nobject O extends A2 with B\n";
    let illegal =
        "illegal inheritance: self type A2 of trait A2 does not conform to self type B\\nof parent trait A";
    assert_eq!(errors_first(trait_), Err(format!("type errors [\"{illegal}\"]")));
    let generic = "trait A[T] { self: T => }\nclass C extends A[String]\n";
    let illegal = "illegal inheritance: self type C of class C does not conform to self type String\\nof parent trait A";
    assert_eq!(errors_first(generic), Err(format!("type errors [\"{illegal}\"]")));
    let many = "class Term[T]\nobject M:\n  val t: Term[Int, Kind] = ???\n";
    let too_many = "Too many type arguments for Term[T]\\nexpected: [T]\\nactual:   [Int, Kind]";
    assert_eq!(errors_first(many), Err(format!("type errors [\"{too_many}\"]")));
    let few = "class Term[A, B]\nobject M:\n  val t: Term[Kind] = ???\n";
    let not_enough = "Not enough type arguments for Term[A, B]\\nexpected: [A, B]\\nactual:   [Kind]";
    assert_eq!(errors_first(few), Err(format!("type errors [\"{not_enough}\"]")));
    let kept = "class P\nobject M:\n  def p(x: P[Int], l: List[Int, P]): Int = x\n";
    let errors = [
        "P does not take type parameters",
        "Too many type arguments for List[A]\nexpected: [A]\nactual:   [Int, P]",
        "Found:    (x : P)\nRequired: Int",
    ];
    assert_eq!(errors_first(kept), Err(format!("type errors {errors:?}")));
    let untyped = "import scala.language.experimental.genericNumberLiterals\nobject M:\n  val x = 1\n";
    assert_eq!(errors_first(untyped), Ok(()));
    let strict = "import scala.language.strictEquality\nclass A\nclass B\nobject M:\n  val b = A() == B()\n";
    let incomparable = "Values of types A and B cannot be compared with == or !=";
    assert_eq!(errors_first(strict), Err(format!("type errors [\"{incomparable}\"]")));
    let unimported =
        strict.replace("object M:\n", "object M:\n  import scala.language.strictEquality as _\n");
    assert_eq!(errors_first(&unimported), Ok(()));
}

#[test]
fn unit_members_replace_classpath_members() {
    let Some(mut u) = universe() else { return };
    let text = "package scala.scalanative.libc\nobject string { def f = 1 }\nobject M { val y = string.f }\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "string.scala", text), Ok(()));
    let libc = u.package("scala.scalanative.libc").expect("libc");
    let strings = u.decl(libc, "string").expect("a lookup");
    assert_eq!(strings.len(), 1);
    assert!(u.symbol(strings[0]).tree.is_none());
}

#[test]
fn each_annotation_keeps_its_string() {
    let Some(mut u) = universe() else { return };
    let text =
        "class Ann(s: String) extends scala.annotation.StaticAnnotation\n@Ann(\"a\") @Ann(\"b\") object La\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "La.scala", text), Ok(()));
    let root = u.package("").expect("the empty package");
    let la = u.decl(root, "La").expect("a lookup")[0];
    let ann = u.decl(root, "Ann").expect("a lookup")[0];
    assert_eq!(u.annotation_strings(la, ann), [Some("a".to_owned()), Some("b".to_owned())]);
}

#[test]
fn each_annotation_keeps_all_its_strings() {
    let Some(mut u) = universe() else { return };
    let text = "class Two(a: String, b: String) extends scala.annotation.StaticAnnotation\n\
                @Two(\"a\", \"b\") @Two(\"c\", b = \"d\") object Lb\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "Lb.scala", text), Ok(()));
    let root = u.package("").expect("the empty package");
    let lb = u.decl(root, "Lb").expect("a lookup")[0];
    let two = u.decl(root, "Two").expect("a lookup")[0];
    let string = |s: &str| Some(s.to_owned());
    assert_eq!(u.annotation_args(lb, two), [vec![string("a"), string("b")], vec![string("c"), None]]);
}

#[test]
fn named_annotation_arguments_take_the_positions_of_the_constructor_of_their_count() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.scalanative.annotation.align\n\
                @align(group = \"g\") class Lc { @align(8, group = \"h\") var x = 0 }\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "Lc.scala", text), Ok(()));
    let root = u.package("").expect("the empty package");
    let lc = u.decl(root, "Lc").expect("a lookup")[0];
    let x = u.decl(lc, "x").expect("a lookup")[0];
    let align = u.annotations(lc)[0];
    let string = |s: &str| Some(s.to_owned());
    assert_eq!(u.annotation_args(lc, align), [vec![string("g")]]);
    assert_eq!(u.annotation_args(x, align), [vec![None, string("h")]]);
}

#[test]
fn unit_objects_in_jdk_packages_are_values() {
    let Some(mut u) = universe() else { return };
    let text = "package java.io\nobject FilenameFilter { val self: Any = FilenameFilter }\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "FilenameFilter.scala", text), Ok(()));
}

#[test]
fn javalib_objects_are_values_when_compiling_javalib() {
    let Some(mut u) = universe() else { return };
    let text = |n: &str| format!("package java.io\nobject {n} {{ val filter: Any = FilenameFilter }}\n");
    let refused = Err("unsupported object of a Java class used as a value".to_owned());
    assert_eq!(type_unit(&mut u, &mut Units::default(), "U1.scala", &text("U1")), refused);
    u.set_javalib_sources();
    assert_eq!(type_unit(&mut u, &mut Units::default(), "U2.scala", &text("U2")), Ok(()));
}

/// javalib 0.5.13's sources see their `_VarHandle` beside the JDK's `VarHandle` (a JDK stub),
/// whose `VarHandleDesc` and static fences they name and whose access methods are signature
/// polymorphic.
#[test]
fn javalib_sources_see_the_jdk_var_handle_beside_their_own() {
    let Some(mut jars) = jars() else { return };
    jars.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(jars.len() - 1..jars.len());
    u.set_javalib_sources();
    let text = "package java.lang.invoke\n\
                abstract class _VarHandle {\n  \
                  def describeConstable(): java.util.Optional[VarHandle.VarHandleDesc] = null\n}\n\
                class Counter { @volatile var n: scala.Long = 0L }\n\
                object Counter {\n  \
                  def next(h: VarHandle, c: Counter): scala.Long = h.getAndAdd(c, 1L).asInstanceOf[scala.Long]\n  \
                  def own(h: _VarHandle): Any = h\n  \
                  def fence(): Unit = VarHandle.acquireFence()\n}\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "VarHandle.scala", text), Ok(()));
    let same = "package java.lang.invoke\nobject Same { def same(h: VarHandle): _VarHandle = h }\n";
    assert!(type_unit(&mut u, &mut Units::default(), "Same.scala", same).is_err());
}

#[test]
fn synthetic_symbols_are_shared() {
    let Some(mut u) = universe() else { return };
    let line = "def f(xs: Int*): Int = if xs.isEmpty then throw Exception() else xs.sum; val y = f(1, 2)";
    for n in 1..=2 {
        let text = format!("object rs$line${n} {{ {line} }}");
        assert_eq!(type_unit(&mut u, &mut Units::default(), "line.scala", &text), Ok(()));
    }
    let scala = u.package("scala").expect("scala");
    let repeated = u.symbol(scala).decls.iter().filter(|&&d| u.symbol(d).name == "<repeated>").count();
    assert_eq!(repeated, 1);
    let ops = u.package("<special-ops>").expect("<special-ops>");
    assert_eq!(u.symbol(ops).decls.iter().filter(|&&d| u.symbol(d).name == "throw").count(), 1);
}

#[test]
fn constructs_diverging_from_dotty_are_refused() {
    let Some(mut u) = universe() else { return };
    let cases = [
        (
            "object U { val f: (? >: (Int, Int)) => Int = (a, b) => a }",
            "untupled parameters of a wildcard formal",
        ),
        (
            "class A(x: Int) { def this(s: String) = this(); def this() = this(0) }",
            "secondary constructor calling a later constructor",
        ),
        (
            "class O(x: Int) { def this(s: String) = this(this.hashCode) }",
            "this in the arguments of a self-constructor call",
        ),
        ("object N { @native def f(): Int = 1 }", "annotation @scala.native"),
        ("class Nv { @native def f(): Int }", "annotation @scala.native"),
        ("object Nw { @native def f(): Int }", "annotation @scala.native"),
        ("object Lv { def f() = { var x: Int = _; x } }", "`_` other than as a variable field's value"),
        (
            "class Fi(i: java.io.InputStream) extends java.io.FilterInputStream(i) { def d(): Unit = in = null }",
            "assignment to a non-variable of javalib",
        ),
    ];
    let no_value = "type errors [\"No singleton value available for";
    let missing = [
        ("object Vg { def g[L <: 1](implicit v: ValueOf[L]) = v.value; val a = g }", no_value),
        (
            "object Sg { val a = 1 }
             object Vs { def s[L <: Sg.type](implicit v: ValueOf[L]): L = v.value; val b = s }",
            no_value,
        ),
        ("object Vu { def u[L <: Unit](implicit v: ValueOf[L]): L = v.value; val c = u }", no_value),
        (
            "trait En[A]; object En { implicit def lit[L <: Int](implicit v: ValueOf[L]): En[L] = new En[L] {} }
             object Ve { def f[A <: 1](implicit e: En[A]): Int = 1; val x = f }",
            "type errors [\"No given instance of type En[A] was found for parameter e of method f",
        ),
    ];
    for (text, error) in missing {
        let outcome = type_unit(&mut u, &mut Units::default(), "t.scala", text).unwrap_err();
        assert!(outcome.starts_with(error), "{text}: {outcome}");
    }
    for (text, what) in cases {
        let outcome = type_unit(&mut u, &mut Units::default(), "t.scala", text);
        assert_eq!(outcome, Err(format!("unsupported {what}")), "{text}");
    }
}

#[test]
fn parent_refinements_of_tracked_parameters_become_members() {
    let Some(mut u) = universe() else { return };
    let flagged = &["-source", "future", "-language:experimental.modularity"];
    for (i, arg) in ["\"bar\"", "List(\"x\").head"].into_iter().enumerate() {
        let text =
            format!("abstract class Foo{i}(tracked val d: String); class Bar{i} extends Foo{i}({arg})");
        assert_eq!(
            type_unit_with(&mut u, &mut Units::default(), ("t.scala", &text), flagged),
            Ok(()),
            "{text}"
        );
    }
    let untracked = "abstract class Foo(val d: String); class Bar extends Foo(\"bar\")";
    assert_eq!(type_unit_with(&mut u, &mut Units::default(), ("t.scala", untracked), flagged), Ok(()));
    let unchanged = "abstract class Foo(tracked val d: String); class Bar(x: String) extends Foo(x)";
    assert!(type_unit_with(&mut u, &mut Units::default(), ("t.scala", unchanged), flagged).is_err());
}

#[test]
fn type_members_parameters_refine_as_aliases_are_refused() {
    let flagged = &["-source", "future", "-language:experimental.modularity"];
    let refused = Err("unsupported type member a parameter refines as an alias".to_owned());
    for sig in ["T: TC[S] as tc](x: S, y: tc.Self)", "T: TC[S]](x: S, y: T.Self)"] {
        let Some(mut u) = universe() else { return };
        let text = format!("trait TC[T]:\n  type Self\ndef f[S, {sig} = ()\n");
        assert_eq!(
            type_unit_with(&mut u, &mut Units::default(), ("t.scala", &text), flagged),
            refused,
            "{text}"
        );
    }
}

#[test]
fn context_bound_companions_beside_inherited_terms_are_refused() {
    let Some(mut u) = universe() else { return };
    let flagged = &["-source", "future", "-language:experimental.modularity"];
    let text = "trait M:\n  type Self\n  def unit: Self\ntrait B:\n  val XX: M { type Self = Int } = \
                null\ntrait AA extends B:\n  type XX: M\n  def x = XX.unit\n";
    assert_eq!(
        type_unit_with(&mut u, &mut Units::default(), ("t.scala", text), flagged),
        Err("unsupported context bound companion beside a term member of its name".to_owned())
    );
}

#[test]
fn context_bound_parameters_dotty_infers_as_tracked_are_typed() {
    let flagged = &["-source", "future", "-language:experimental.modularity"];
    let coll = "trait Coll[Self]:\n  type Pos\n";
    let cases = [
        format!("{coll}def first[S: Coll](s: S) = 1\n"),
        format!("{coll}class C[S: Coll](s: S)\n"),
        format!("{coll}given g: [S] => (c: Coll[S]) => Coll[List[S]]:\n  type Pos = Int\n"),
        format!("{coll}def first(s: Int) =\n  def local[S: Coll](s: S) = 1\n  2\n"),
        "trait Eq[Self]\ndef first[S: Eq](s: S) = 1\n".to_owned(),
    ];
    for text in cases {
        let Some(mut u) = universe() else { return };
        assert_eq!(
            type_unit_with(&mut u, &mut Units::default(), ("t.scala", &text), flagged),
            Ok(()),
            "{text}"
        );
    }
}

#[test]
fn import_cycles_through_a_member_selection_are_refused() {
    let Some(mut u) = universe() else { return };
    let cycle = |import: &str, p: &str| {
        format!(
            "package {p}\nobject A {{ import {import}.*; type T = U; def a: T = 1 }}\n\
             object B {{ export A.*; object C {{ type U = Int }}; type U = Int; def b: T = a }}\n"
        )
    };
    let refused = Err("unsupported cyclic reference involving an import".to_owned());
    assert_eq!(type_unit(&mut u, &mut Units::default(), "t.scala", &cycle("p1.B.C", "p1")), refused);
    assert_eq!(type_unit(&mut u, &mut Units::default(), "t.scala", &cycle("p2.B", "p2")), Ok(()));
}

#[test]
fn annotations_of_imported_objects_skip_the_import_being_typed() {
    let Some(mut u) = universe() else { return };
    let unit = "package p\nimport Impl._\nclass marker extends scala.annotation.StaticAnnotation\n\
                @marker private object Impl { def mk(): Int = 1 }\nobject M { def f: Int = mk() }\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "t.scala", unit), Ok(()));
}

/// #816: `summonFrom` evidence leaves `E` and `A` of `either` open; `A <: Int` then fails for a body
/// of type `String`. dotty reports E007 for it, and lists only it in `typeCheckErrors`.
#[test]
fn mismatches_after_summon_from_evidence_are_errors_and_listed_by_type_check_errors() {
    let Some(mut u) = universe() else { return };
    let either = "import scala.compiletime.{error, summonFrom}\nfinal class Label[-T]\nobject either:\n  \
        inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = Right(body(using new Label))\n  \
        extension [E, A](inline t: Either[E, A])\n    transparent inline def ok(): A =\n      \
        summonFrom {\n        case given Label[Either[E, Nothing]] => t.toOption.get\n        \
        case _ => error(\"no either\")\n      }\nimport either.ok\n";
    let program = |pkg: &str, body: &str| {
        format!("package {pkg}\n{either}object M:\n  val fail1: Either[Int, String] = Left(1)\n  {body}\n")
    };
    let plain = program("p1", "val r: Either[Int, Int] = either(fail1.ok())");
    let typed = type_unit(&mut u, &mut Units::default(), "t.scala", &plain);
    assert!(typed.as_ref().is_err_and(|e| e.starts_with("type errors")), "{typed:?}");
    let checked = program(
        "p2",
        r#"val e = scala.compiletime.testing.typeCheckErrors("val r: Either[Int, Int] = either(fail1.ok())")"#,
    );
    let listed = dump(&mut u, &SourceFile::new("t.scala", &checked), &[], false, false);
    assert!(!listed.starts_with("== "), "{}", listed.lines().next().unwrap_or_default());
    let error = ["#String:\"Found:    String\\nRequired: Int\"", "#Int:\"41\""];
    assert!(error.iter().all(|e| listed.contains(e)), "typeCheckErrors without the error: {listed}");
    assert_eq!(listed.matches("testing.Error$.apply").count(), 1, "not one error: {listed}");
}

#[test]
fn annotations_of_objects_skip_named_imports_of_their_members() {
    let Some(mut u) = universe() else { return };
    let unit = "package p\npackage q\nimport p.q.TrieMap.Policy\n\
                @SerialVersionUID(3L) object TrieMap { class Policy }\nclass C(p: Policy)\n";
    assert_eq!(type_unit(&mut u, &mut Units::default(), "t.scala", unit), Ok(()));
}
