use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// The library; none, with a message, where it is not downloaded.
fn universe() -> Option<Universe> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    Some(Universe::open(&jars).unwrap())
}

/// Asserts that compiling `text` alone gives the warnings `expected`, each as `LINE:COLUMN CODE`.
#[track_caller]
fn check(text: &str, expected: &[&str]) {
    check_with(&[], text, expected);
}

/// Asserts what `check` does with the compiler options `options`.
#[track_caller]
fn check_with(options: &[&str], text: &str, expected: &[&str]) {
    let Some(mut u) = universe() else { return };
    let source = SourceFile::new("case.scala", text);
    let config = Config::from_options(options);
    let options = lower::Options::checked(options).unwrap();
    let compiled = lower::compile_with(&mut u, &source, config, None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));

    let diags = options.shown_warnings(diags, std::slice::from_ref(&source));
    let shown = |d: &syntax::diag::Diagnostic| {
        let before = &text[..d.start as usize];
        let column = before.len() - before.rfind('\n').map_or(0, |i| i + 1);
        let code = d.id.map_or("-".into(), |id| id.code.to_string());
        (before.matches('\n').count() + 1, format!("{column} {code}"))
    };
    let mut found: Vec<(usize, String)> = diags.items.iter().map(shown).collect();
    found.sort();
    let found: Vec<String> = found.into_iter().map(|(line, rest)| format!("{line}:{rest}")).collect();
    assert_eq!(found, expected);
}

/// Type arguments bounded by their own class are determined as far as dotty's maximal arguments
/// give them, as `Ord[Foo]` of `trait Ord[+T <: Ord[T]]` (#1339).
#[test]
fn arguments_with_bounds_naming_parameters() {
    let text = "trait Ord[+T <: Ord[T]]
trait Inv[T <: Inv[T]]
trait Con[-T <: Con[T]]
class CInv[T <: CInv[T]]
class Foo extends Ord[Foo]
class IFoo extends Inv[IFoo]
class KFoo extends Con[KFoo]
class CFoo extends CInv[CFoo]
trait Two[+A, +B <: List[A]]
trait TwoInv[A, B <: List[A]]
trait Low[+A, +B >: A]
trait LowC[-A, -B >: A]
trait Mut[+A <: Mut2[A, B], +B <: Mut2[A, B]]
trait Mut2[+A, +B]
trait Bounded[+A <: Option[Int]]
trait Rec1[+A <: Option[Rec1[A]]]
trait Rec2[+A <: Any { def x: A }]
trait Sub[+T <: Ord[T]] extends Ord[T]
object Main {
  def a(x: Any) = x.isInstanceOf[Ord[Foo]]
  def b(x: Any) = x match { case _: Ord[Foo] => 1; case _ => 2 }
  def c(x: Any) = x.isInstanceOf[Inv[IFoo]]
  def d(x: Any) = x.isInstanceOf[Con[KFoo]]
  def e(x: Any) = x.isInstanceOf[CInv[CFoo]]
  def f(x: Any) = x.isInstanceOf[Two[Int, List[Int]]]
  def g(x: Any) = x.isInstanceOf[Two[Any, List[Any]]]
  def h(x: Any) = x.isInstanceOf[TwoInv[Any, List[Any]]]
  def i(x: Any) = x.isInstanceOf[Low[Any, Any]]
  def j(x: Any) = x.isInstanceOf[Low[Int, Any]]
  def k(x: Any) = x.isInstanceOf[LowC[Nothing, Nothing]]
  def l(x: Any) = x.isInstanceOf[LowC[Int, Int]]
  def m(x: Any) = x.isInstanceOf[Bounded[Option[Int]]]
  def n(x: Any) = x.isInstanceOf[Bounded[Some[Int]]]
  def o(x: Any) = x.isInstanceOf[Two[Int, Nothing]]
  def p(x: Any) = x.isInstanceOf[Ord[Nothing]]
  def q(x: Any) = x.isInstanceOf[Two[Any, List[Int]]]
  def r(x: Ord[Foo]) = x.isInstanceOf[Sub[Foo]]
  def s(x: Any) = x.isInstanceOf[Sub[Foo]]
  def t(x: Any) = x.isInstanceOf[Rec1[None.type]]
  def u(x: Any) = x.isInstanceOf[Rec1[Option[Nothing]]]
  def v(x: Any) = x.isInstanceOf[Two[Any, ::[Any]]]
  def w(x: Any) = x.isInstanceOf[Ord[Foo & Ord[Nothing]]]
  def y(x: Any) = x.isInstanceOf[Ord[Ord[Nothing]]]
  def z(x: Any) = x.isInstanceOf[Low[Int, Int]]
  def aa(x: Any) = x.isInstanceOf[Con[Nothing]]
  def ab(x: Any) = x.isInstanceOf[Ord[?]]
  def ac(x: Any) = x.isInstanceOf[Inv[?]]
  def ad(x: Any) = x.isInstanceOf[Inv[? <: IFoo]]
  def ae(x: Any) = x.isInstanceOf[TwoInv[?, ? <: List[Any]]]
}
";
    check(
        text,
        &[
            "22:18 E092",
            "23:18 E092",
            "24:18 E092",
            "25:18 E092",
            "27:18 E092",
            "29:18 E092",
            "31:18 E092",
            "33:18 E092",
            "34:18 E092",
            "36:18 E092",
            "41:18 E092",
            "44:18 E092",
            "48:19 E092",
        ],
    );
}

/// As above for path-dependent, higher-kinded and Java bounds (#1339).
#[test]
fn arguments_with_path_dependent_and_higher_kinded_bounds() {
    let text = "class O {
  class X
  class Y extends X
  trait I[+T <: X]
  trait J[T <: J[T]]
}
trait Pair[A <: Pair[A, B], B <: Pair[A, B]]
trait Sub2[A, B <: A]
trait Sub3[+A <: Option[Int], +B <: A]
trait Mix[+A, -B >: A]
trait MixI[A, -B >: A]
trait Dep[A, +B <: List[A]]
trait Cyc[+A <: List[B], +B <: List[A]]
final class Fin[T <: Fin[T]]
final class FI(val i: Int)
trait Tr[T <: FI]
trait Base[A]
trait Der[A, B <: Base[A]] extends Base[A]
class KK[F[_] <: List[?]]
trait KC[+F[_] <: List[Int]]
trait KF[F[X] <: KF[F]]
class Self[T <: Self[T]] {
  def eq1(x: Any) = x.isInstanceOf[Self[T]]
  def eq2(x: Any) = x match { case s: Self[T] => 1; case _ => 2 }
}
object Main {
  val o = new O
  val o2 = new O
  def a(x: Any) = x.isInstanceOf[o.I[o.X]]
  def b(x: Any) = x.isInstanceOf[o.I[o.Y]]
  def c(x: Any) = x.isInstanceOf[o.J[? <: o.J[?]]]
  def d(x: Any) = x.isInstanceOf[Pair[?, ?]]
  def e(x: Any) = x.isInstanceOf[Pair[?, ? <: Pair[?, ?]]]
  def f(x: Any) = x.isInstanceOf[Sub2[?, ?]]
  def g(x: Any) = x.isInstanceOf[Sub3[Option[Int], Option[Int]]]
  def i(x: Any) = x.isInstanceOf[Mix[Any, Any]]
  def m(x: Any) = x.isInstanceOf[Dep[Int, List[Int]]]
  def n(x: Any) = x.isInstanceOf[Cyc[List[Nothing], List[Nothing]]]
  def p(x: Any) = x.isInstanceOf[Fin[Nothing]]
  def q(x: Any) = x.isInstanceOf[Fin[?]]
  def r(x: Any) = x.isInstanceOf[Tr[FI]]
  def s(x: Base[Int]) = x.isInstanceOf[Der[Int, ?]]
  def t(x: Base[Int]) = x.isInstanceOf[Der[Int, ? <: Base[Int]]]
  def u(x: Base[Int]) = x.isInstanceOf[Der[Int, Base[Int]]]
  def v(x: Base[? <: String]) = x.isInstanceOf[Der[? <: String, ?]]
  def w(x: Any) = x.isInstanceOf[KK[List]]
  def z(x: Any) = x.isInstanceOf[Comparable[String]]
  def aa(x: Any) = x.isInstanceOf[Enum[?]]
  def ab(x: AnyRef) = x match { case e: Enum[e] => 1; case _ => 2 }
  def ag(x: Any) = x.isInstanceOf[Sub2[? <: Int, ? <: Int]]
  def ah(x: Any) = x.isInstanceOf[Pair[?, ? <: Pair[?, Nothing]]]
}
";
    check(
        text,
        &[
            "23:20 E092",
            "24:35 E092",
            "30:18 E092",
            "36:18 E092",
            "37:18 E092",
            "44:24 E092",
            "46:18 E092",
            "47:18 E092",
            "50:19 E092",
            "51:19 E092",
        ],
    );
}

/// A covariant argument given as its parameter's bound is determined, also with explicit nulls, as
/// erasure compares without them (#1345).
#[test]
fn covariant_arguments_at_their_bounds() {
    let text = "class Ty
trait Tree[+T <: Ty | Null]
trait DefTree[+T <: Ty | Null] extends Tree[T]
trait Bounded[+T <: Option[Int]]
object M {
  def a(t: Tree[Ty]) = t match { case _: DefTree[Ty] => 1; case _ => 2 }
  def b(t: Tree[Ty]) = t.isInstanceOf[DefTree[Ty]]
  def c(x: Any) = x match { case _: Bounded[Option[Int]] => 1; case _ => 2 }
}
";
    check(text, &[]);
    check_with(&["-Yexplicit-nulls"], text, &[]);
}

/// The type tests in the expansion of an inline method are checked with the types of the call, once
/// for each place in the method, the calls' order aside (#1353).
#[test]
fn tests_in_expansions_of_the_same_file() {
    let text = "object S:
  inline def f(x: Any): Boolean = x.isInstanceOf[Vector[Int]]
  inline def pat[T](x: Seq[T]): Int = x match
    case l: List[Int] => 1
    case _ => 6
  inline def unused(x: Any): Boolean = x.isInstanceOf[Vector[Int]]
  inline def outer(x: Any): Boolean = f(x)
object T:
  val any: Any = 1
  val a = S.f(any)
  val b = S.f(any)
  val c = S.pat[Int](Seq(1))
  val d = S.pat[String](Seq(\"s\"))
  val e = S.outer(any)
  val g = S.f(Vector(1))
";
    check(text, &["2:34 E092", "4:9 E092"]);
}

/// A type pattern under a GADT bound in an inline method warns where a call makes it unchecked
/// (#1338).
#[test]
fn patterns_in_expansions_of_gadt_matches() {
    let text = "class GadtSingletonCasts {
  class Exactly[T]
  def e[T]: Exactly[T] = ???

  inline def g1[T](t: T): Int =
    e[T] match {
      case _: Exactly[Int] => t
      case _ => 0
    }

  inline def g3[T](t: T): Int =
    e[T] match {
      case _: Exactly[Int] => val i: Int = t; i
      case _ => 0
    }

  inline def lit[T](t: T): T =
    e[T] match {
      case _: Exactly[Int] => 23
      case _ => t
    }

  def a1 = g1[Int](5)
  def a3 = g3[Int](5)
  def b1(y: Int) = g1[Int](y)
  def c = lit[Int](5)
  def d = lit[String](\"s\")
}
";
    check(text, &["8:11 E121", "14:11 E121", "19:11 E092", "20:11 E121"]);
}

/// A case after an extractor whose result always matches is unreachable, not one after an extractor
/// that may fail (#1338).
#[test]
fn cases_after_irrefutable_extractors() {
    let text = "object Twice:
  def unapply(i: Int): Some[Int] = Some(i * 2)
object Maybe:
  def unapply(i: Int): Option[Int] = Some(i)
object Pair:
  def unapply(i: Int): (Int, Boolean) = (i, true)
object M:
  def f(i: Int): Int = i match
    case Twice(t) => t
    case _ => 0
  def g(i: Int): Int = i match
    case Maybe(t) => t
    case _ => 0
  def h(i: Int): Int = i match
    case Pair(t, true) => t
    case Pair(t, _) => 1
    case _ => 0
  def k(i: Int): Int = i match
    case Twice(1) => 1
    case _ => 0
";
    check(text, &["10:9 E030", "17:9 E030"]);
}

/// A wildcard case after all values but `null` of a union with `Null` is reached only by `null`,
/// one after `null` too is unreachable (#1338).
#[test]
fn wildcard_cases_of_unions_with_null() {
    let text = "sealed trait E1
object U:
  def f(x: Option[Int] | Null): Int = x match
    case Some(_) => 1
    case None => 2
    case _ => 3
  def f0(x: Null | Option[Int]): Int = x match
    case Some(_) => 1
    case None => 2
    case _ => 3
  def g(x: String | Null): Int = x match
    case s: String => 1
    case _ => 3
  def h(x: Option[Int] | Null): Int = x match
    case Some(_) => 1
    case None => 2
    case null => 3
    case _ => 4
  def i(x: Option[Int] | Null): Int = x match
    case Some(_) => 1
    case null => 3
    case None => 2
  def j(x: Int | Null): Int = x match
    case i: Int => 1
    case _ => 3
  def k(x: Option[Int] | Null): Int = x match
    case null => 1
    case _ => 3
  def l(x: (Option[Int] | Null, Int)): Int = x match
    case (Some(_), _) => 1
    case (None, _) => 2
    case (_, _) => 3
  def m(x: Null): Int = x match
    case null => 1
    case _ => 3
  def n(x: Option[Int] | Null | Int): Int = x match
    case Some(_) => 1
    case None => 2
    case _: Int => 2
    case _ => 3
  def o(x: Option[Int] | Null): Int = x match
    case _: Option[Int] => 1
    case y => 3
  def p(x: Option[Int] | Null): Int = x match
    case Some(_) => 1
    case None => 2
    case _ => 3
    case _ => 4
  def q(x: Option[Int] | Null): Int = x match
    case Some(_) => 1
    case _ => 3
";
    check(
        text,
        &[
            "6:9 E121",
            "10:9 E121",
            "13:9 E121",
            "18:9 E030",
            "25:9 E121",
            "32:9 E030",
            "35:9 E030",
            "40:9 E121",
            "43:9 E121",
            "47:9 E121",
            "48:9 E030",
        ],
    );
}

/// A case nested cases of the same extractor cover together is unreachable (#1338).
#[test]
fn cases_covered_by_nested_cases_together() {
    let text = "sealed trait F[+A]
case class Pure[A](a: A) extends F[A]
case class FlatMap[A, B](fa: F[A], f: A => F[B]) extends F[B]
sealed trait G[A]
case class GP[A](a: A) extends G[A]
case class GF[A, B](fa: G[A], f: A => G[B]) extends G[B]
case class GI(i: Int) extends G[Int]
sealed trait L[+A]
case object N extends L[Nothing]
case class C[+A](h: A, t: L[A]) extends L[A]
object U:
  def run[A](f: F[A]): Int = f match
    case Pure(a) => 1
    case FlatMap(Pure(a), g) => 2
    case FlatMap(FlatMap(x, g), h) => 3
    case FlatMap(fa, g) => 4
  def run2[A](f: F[A]): Int = f match
    case Pure(a) => 1
    case FlatMap(Pure(a), g) => 2
    case FlatMap(fa, g) => 4
  def run3[A](f: F[A]): Int = f match
    case Pure(a) => 1
    case FlatMap(Pure(a), g) => 2
    case FlatMap(FlatMap(x, g), h) => 3
  def run4[A](f: F[A]): Int = f match
    case Pure(a) => 1
    case FlatMap(Pure(a), g) => 2
    case FlatMap(FlatMap(Pure(x), g), h) => 3
    case _ => 4
  def run5(f: F[Int]): Int = f match
    case Pure(a) => 1
    case FlatMap(Pure(a), g) => 2
    case FlatMap(FlatMap(x, g), h) => 3
    case _ => 4
  def g1[A](f: G[A]): Int = f match
    case GP(a) => 1
    case GI(a) => 1
    case GF(GP(a), g) => 2
    case GF(GI(a), g) => 2
    case GF(GF(x, g), h) => 3
    case GF(fa, g) => 4
  def g2[A](f: G[A]): Int = f match
    case GP(a) => 1
    case GI(a) => 1
    case GF(GP(a), g) => 2
    case GF(GF(x, g), h) => 3
    case GF(fa, g) => 4
  def g3(f: G[String]): Int = f match
    case GP(a) => 1
    case GF(GP(a), g) => 2
    case GF(GI(a), g) => 2
    case GF(GF(x, g), h) => 3
    case GF(fa, g) => 4
  def l1[A](l: L[A]): Int = l match
    case N => 0
    case C(h, N) => 1
    case C(h, C(i, t)) => 2
    case C(h, t) => 3
  def l2[A](l: L[Option[A]]): Int = l match
    case N => 0
    case C(Some(h), N) => 1
    case C(None, N) => 1
    case C(h, C(i, t)) => 2
    case C(h, t) => 3
  def l3[A](l: List[List[A]]): Int = l match
    case Nil => 0
    case Nil :: Nil => 1
    case (x :: y) :: Nil => 1
    case x :: Nil => 1
    case x :: (y :: z) => 2
    case x :: y => 2
";
    check(text, &["16:9 E030", "41:9 E030", "53:9 E030", "58:9 E030", "64:9 E030", "69:9 E030", "71:9 E030"]);
}

/// The cases of `summonFrom` and an inline match in a local inline method do not warn, its other
/// type tests once where a call expands them (#1371).
#[test]
fn tests_in_local_inline_methods() {
    let text = "import scala.compiletime.summonFrom

object M {
  case class K[T](s: String)
  given K[Int] = K(\"a\")
  def summoned: String = { inline def f = summonFrom { case _: K[Int] => \"yes\"; case _ => \"no\" }; f }
  def matched: String = {
    inline def f(inline x: Any): String = inline x match { case _: K[Int] => \"yes\"; case _ => \"no\" }
    f(K[Int](\"a\")) + f(1)
  }
  def runtime(a: Any): Int = {
    inline def f(x: Any): Int = x match { case _: K[Int] => 1; case _ => 2 }
    inline def unused(x: Any): Int = x match { case _: K[Int] => 1; case _ => 2 }
    f(a) + f(K[Int](\"a\"))
  }
}
";
    check(text, &["12:47 E092"]);
}

/// Reachable cases whose earlier cases or class arguments the spaces know only as wildcards do not
/// warn: a trait without children, a contravariant argument, children of an unsolved type (#1338).
#[test]
fn reachable_cases_of_wildcard_types() {
    let text = "trait Exec[T <: Exec[T]]
sealed trait Next[+T, +H]
sealed trait Right[T <: Exec[T], H] extends Next[T, H]
case object Empty extends Next[Nothing, Nothing]
trait Branch[T <: Exec[T], H] {
  def next: Next[T, H]
  def option: Option[Next[T, H]] = next match {
    case b: Right[?, ?] => Some(b)
    case Empty => None
  }
}

class Type
class Tree[-T >: Null]
case class Select[-T >: Null](qual: Tree[T]) extends Tree[T]
trait Trees {
  type ThisTree <: Tree[Type]
  val tree: ThisTree
  def test = tree match {
    case Select(q) => 1
    case s: Select[t] => 2
  }
}

sealed trait Exp[T]
case class IntExp(x: Int) extends Exp[Int]
case class StrExp(x: String) extends Exp[String]
trait Txn[T <: Txn[T]]
case class Obj(o: AnyRef) extends Txn[Obj] with Exp[AnyRef]
class Foo {
  def bar[A <: Txn[A]](x: Exp[A]): Unit = x match
    case IntExp(x) =>
    case StrExp(x) =>
    case Obj(o) =>
}
";
    check(text, &[]);
}

/// A test for `Singleton` in an inline method is an error at the call (#1353).
#[test]
fn tests_for_singleton_in_expansions_are_errors_at_the_call() {
    let Some(mut u) = universe() else { return };
    let text = "object O:
  inline def g(x: Any): Boolean = x.isInstanceOf[String & Singleton]
  def f = g(\"a\")
";
    let source = SourceFile::new("case.scala", text);
    let Err(refusal) = lower::compile_with(&mut u, &source, Config::from_options(&[]), None) else {
        panic!("compiled: {text}")
    };
    let mut errors: Vec<(u32, &str)> =
        refusal.diags.items.iter().map(|d| (d.start, d.message.as_str())).collect();
    errors.dedup();
    let at = text.find("g(\"").unwrap() as u32;
    assert_eq!(errors, [(at, "trait Singleton cannot be used in runtime type tests")]);
}

/// A class argument refined by a GADT bound is determined by the selector's type (#1339).
#[test]
fn arguments_bounded_by_enums() {
    let text = "class S[E <: Enum[E]] extends java.util.ArrayList[E]
object Det:
  def g[E <: Enum[E]](c: java.util.Collection[E]): Int = c match
    case e: S[E] => e.size
    case _ => -1
";
    check(text, &[]);
}

/// An invariant argument bounded by a class final in the JDK is determined, not one bounded by a
/// class final only in Scala Native's javalib.
#[test]
fn arguments_bounded_by_final_jdk_classes() {
    let text = "class Final[T <: java.math.MathContext]
class Open[T <: java.security.AccessControlException]
object M:
  def a(x: Any) = x.isInstanceOf[Final[java.math.MathContext]]
  def b(x: Any) = x.isInstanceOf[Open[java.security.AccessControlException]]
";
    check(text, &["5:18 E092"]);
}

/// A case matching nothing warns only with a later reachable case, not where the later ones match
/// nothing either, as `Obj(o)` of an `Exp[AnyRef]` for `Exp[A]` with `A <: Txn[A]` (#1375).
#[test]
fn cases_matching_nothing_without_a_reachable_one() {
    let text = "sealed trait Exp[T]
object UnitExp extends Exp[Unit]
trait Txn[T <: Txn[T]]
case class Obj(o: AnyRef) extends Txn[Obj] with Exp[AnyRef]
case class Own(o: Int) extends Txn[Own] with Exp[Own]
class Foo:
  def bar[A <: Txn[A]](x: Exp[A]): Unit = x match
    case UnitExp =>
    case Obj(o) =>
  def own[A <: Txn[A]](x: Exp[A]): Unit = x match
    case UnitExp =>
    case Own(o) =>
  def wild[A <: Txn[A]](x: Exp[A]): Unit = x match
    case UnitExp =>
    case _ =>
";
    check(text, &["11:9 E030", "14:9 E030"]);
}

/// Each case matching nothing before the reachable one warns, also for a selector of an abstract
/// type argument that some children do not fit (#1385).
#[test]
fn all_cases_matching_nothing_before_a_reachable_one() {
    let text = "sealed trait Exp[T]
case class Lit(i: Int) extends Exp[Int]
case class Lit2(i: Int, j: Int) extends Exp[Int]
object UnitExp extends Exp[Unit]
case class Str(s: String) extends Exp[String]
case class Gen[T](t: T) extends Exp[T]
object Reach:
  def f[A <: String](x: Exp[A]): Int = x match
    case UnitExp => 1
    case Lit(_) => 2
    case Str(_) => 3
    case Gen(_) => 4
  def g[A <: String](x: Exp[A]): Int = x match
    case Lit(_) => 2
    case Lit2(_, 3) => 2
    case Str(_) => 3
    case _ => 4
  def h[A](x: Exp[A]): Int = x match
    case Lit(_) => 2
    case UnitExp => 1
    case _ => 2
";
    check(text, &["9:9 E030", "10:9 E030", "14:9 E030", "15:9 E030"]);
}

/// A match on a union of a refined sealed type and `Null` compiles, its cases checked by the
/// type refined; dotty calls the last case unreachable, though it matches `null` (#1384).
#[test]
fn cases_of_refined_sealed_types() {
    let text = "sealed trait T1
case class CB(x: Int) extends T1
trait M
object O:
  def f(x: (T1 { def y: Int }) | Null) = x match
    case CB(_) => 1
    case null => 2
    case _ => 3
  def g(x: (T1 & M) | Null) = x match
    case _: CB => 1
    case _ => 3
";
    check(text, &["8:9 E030", "11:9 E121"]);
}

/// A child of a sealed type applied to a higher-kinded type parameter has values (#1384).
#[test]
fn cases_of_sealed_types_of_higher_kinded_parameters() {
    let text = "sealed abstract class Or[+G, +B]
final case class Good[+G](g: G) extends Or[G, Nothing]
final case class Bad[+B](b: B) extends Or[Nothing, B]
sealed abstract class Every[+T]
final case class One[+T](x: T) extends Every[T]
object O:
  def f[G, E, EVERY[b] <: Every[b]](a: Or[G, EVERY[E]]) = a match
    case Good(g) => 1
    case Bad(b) => 2
";
    check(text, &[]);
}

/// An anonymous or local child of a later method keeps the last case reachable (#1384).
#[test]
fn cases_of_sealed_types_with_later_unnamed_children() {
    let text = "sealed trait T
case class A() extends T
sealed trait S
case class B() extends S
object Later:
  def f(x: T) = x match
    case A() => 1
    case _ => 2
  def g(x: (T { def y: Int }) | Null) = x match
    case A() => 1
    case null => 2
    case _ => 3
  def h(x: S) = x match
    case B() => 1
    case _ => 2
  def k(x: S) = x match
    case B() => 1
    case B() => 2
    case _ => 3
  def t: T = new T { def y = 1 }
  def s: S =
    class L extends S
    L()
";
    check(text, &["18:9 E030"]);
}

/// The arguments of tuple, `Some` and custom extractor patterns are tested on the values matched,
/// not on the types they are typed against (#1385).
#[test]
fn argument_patterns_of_extractors() {
    let text = "object Ext:
  def unapply(x: List[Int]): Option[Int] = x.headOption
object Args:
  def a(x: Any): Any = (x, 1) match
    case (l: List[Int], 1) => l
    case _ => 1
  def b(x: Any, y: Seq[Int]): Any = (x, y) match
    case (l: List[Int], m: List[Int]) => l
    case (_, _: List[Int]) => 2
    case _ => 1
  def c(x: Any): Any = x match
    case Ext(y) => y
    case _ => 1
  def d(x: Option[Any]): Any = x match
    case Some(Ext(y)) => y
    case _ => 1
  def e(x: Any): Any = ((x, 1), 2) match
    case ((l: List[Int], 1), _) => l
    case _ => 1
";
    check(text, &["5:10 E092", "8:10 E092", "12:9 E092", "15:14 E092", "18:11 E092"]);
}

/// The pattern of a splice in a quote pattern is tested on a value of its own type, also at a
/// repeated parameter; the patterns in it and those outside quotes on the values matched (#1385).
#[test]
fn patterns_of_splices_in_quote_patterns() {
    let text = "import scala.quoted.*
object Ints { def unapply(x: Expr[List[Int]]): Option[Int] = Some(1) }
object Seqs { def unapply[A](x: List[Seq[A]]): Option[Seq[A]] = x.headOption }
object P { def unapply(x: Expr[Any]): Option[(List[(Int, Int)], Int)] = None }
def any(x: Any): Int = 1
def fixed(a: Int, xs: Int*): Int = 1
def f(m: Expr[Any])(using Quotes): Any = m match
  case '{ Map(${Varargs(a)}) } => a
  case '{ List(${Varargs(a)}*) } => a
  case '{ fixed(${Expr(n)}, ${Varargs(a)}) } => a
  case '{ fixed(${Expr(n)}, ${Varargs(a)}*) } => a
  case '{ List(${Ints(a)}, ${Varargs(b)}) } => a
  case '{ any(${b @ Ints(n)}) } => b
  case '{ any(${n: Expr[List[Int]]}) } => n
  case '{ any(${P(Seqs(args), 1)}) } => args
  case _ => -1
def g(m: Expr[Any]): Any = m match
  case P(Seqs(args), 1) => args
  case Ints(n) => n
  case _ => -1
";
    check(text, &["15:18 E092", "18:9 E092", "19:7 E092"]);
}

/// The branches of an `if` are matched by their own types, though the pattern is typed against
/// their join `List[V[Int] | D[Int]]` (#1382).
#[test]
fn argument_patterns_of_joined_branches() {
    let text = "class V[T]
class D[T]
type U = List[V[Int]] | List[D[Int]]
object Join:
  def f(b: Boolean) =
    (if b then (1, List(new V[Int])) else (2, List(new D[Int]))) match
      case (q, r: (List[V[Int]] | List[D[Int]])) => r
  def g(b: Boolean) =
    (if b then Some(List(new V[Int])) else Some(List(new D[Int]))) match
      case Some(r: U) => r
      case _ => Nil
  def h(b: Boolean) =
    (if b then ((1, List(new V[Int])), 2) else ((2, List(new D[Int])), 3)) match
      case ((q, r: U), _) => r
  def i(x: Either[List[V[Int]], Int] | Either[List[D[Int]], Int]) = x match
    case Left(r: U) => 1
    case Right(_) => 2
  def j(x: Any): Any = (x, 1) match
    case (l: List[Int], _) => l
    case _ => 1
";
    check(text, &["11:11 E121", "16:14 E092", "19:10 E092"]);
}

/// A test for a class of the method warns unless the value's type is of the same method (#1385).
#[test]
fn tests_for_local_classes() {
    let text = "class Outer:
  class Inner
  def m(x: Any): Int = x match
    case i: Inner => 1
    case _ => 0
object Loc:
  def f(x: Any): Int =
    case class Marker(value: Int)
    x match
      case m: Marker => m.value
      case Marker(_) => 2
      case _ => 0
  def g(x: Any): Boolean =
    class Marker
    x.isInstanceOf[Marker]
  def h(): Int =
    trait B
    class C extends B
    class D extends B
    val b: B = new C
    b match
      case c: C => 1
      case _ => 2
  def i(): Int =
    class Marker
    def inner(y: Marker | Int): Int = y match
      case m: Marker => 1
      case _ => 2
    inner(3)
";
    check(text, &["10:11 E092", "11:11 E030", "15:4 E092", "27:11 E092"]);
}

/// An application of a higher-kinded parameter may be any type its bounds allow, so a child of a
/// type of its own fits, as `Lit` with `Lit extends Exp[Int]` for `F[A]`; dotty also calls the
/// case of `Lst` unreachable for the bounded `F`, though it is taken (#1385).
#[test]
fn cases_of_sealed_types_of_applied_parameters() {
    let text = "sealed trait Exp[T]
case class Lit(i: Int) extends Exp[Int]
case class Lst(i: List[Int]) extends Exp[List[Int]]
object Applied:
  def f[F[_], A](x: Exp[F[A]]) = x match
    case Lit(_) => 1
    case Lst(_) => 2
    case _ => 3
  def g[F[X] <: Iterable[X], A](x: Exp[F[A]]) = x match
    case Lit(_) => 1
    case Lst(_) => 2
    case _ => 3
";
    check(text, &["10:9 E030"]);
}

/// Children nested in later objects, classes and blocks, and anonymous ones named by an alias or
/// a renaming import, keep the last case reachable (#1384).
#[test]
fn cases_of_sealed_types_with_later_nested_children() {
    let text = "sealed trait T
case class A() extends T
sealed trait S
case class B() extends S
sealed trait U[X]
case class C() extends U[Int]
sealed trait V
case class D() extends V
sealed trait W
case class E() extends W
object Later:
  def f(x: T) = x match
    case A() => 1
    case _ => 2
  def g(x: S) = x match
    case B() => 1
    case _ => 2
  def h(x: U[Int]) = x match
    case C() => 1
    case _ => 2
  def i(x: V) = x match
    case D() => 1
    case _ => 2
  def j(x: W) = x match
    case E() => 1
    case _ => 2
  object I:
    object J:
      class L extends T
  def s: S =
    object K:
      class L extends S
    K.L()
  type UU[X] = U[X]
  def u: U[Int] = new UU[Int] {}
  def v: V =
    import Holder.VV as Renamed
    new Renamed {}
object Holder:
  type VV = V
";
    check(text, &["26:9 E121"]);
}

/// The value cases of an enum with written parents are checked as its other cases (#1384).
#[test]
fn cases_of_enums_with_written_parents() {
    let text = "enum Planet(val m: Double):
  case Earth extends Planet(1.0)
  case Mars extends Planet(2.0)
enum Op[+A]:
  case Plus extends Op[Int]
  case Str(s: String) extends Op[String]
enum Simple:
  case A, B
object En:
  def a(x: Planet) = x match
    case Planet.Earth => 1
    case Planet.Mars => 2
    case _ => 3
  def b[T](x: Op[T]) = x match
    case Op.Plus => 1
    case Op.Str(_) => 2
    case _ => 3
  def c[T <: String](x: Op[T]) = x match
    case Op.Plus => 1
    case Op.Str(_) => 2
    case _ => 3
  def d(x: Simple) = x match
    case Simple.A => 1
    case Simple.B => 2
    case _ => 3
  def e(x: Op[String]) = x match
    case Op.Plus => 1
    case Op.Str(_) => 2
    case _ => 3
";
    check(text, &["13:9 E121", "19:9 E030", "25:9 E121", "27:9 E030", "29:9 E121"]);
}

/// A wildcard case after a constant that is the selector's only value is unreachable (E030, #1612).
#[test]
fn wildcards_after_the_constant_of_the_selector() {
    let text = "def f = 1 match { case 1 => 1; case _ => 2 }
def g = { val c: 1 = 1; c match { case 1 => 1; case _ => 2 } }
def h(c: Int) = c match { case 1 => 1; case _ => 2 }
";
    check(text, &["1:36 E030", "2:52 E030"]);
}

/// A match on a sealed trait with a refinement misses the children that fit it (E029, #1634).
#[test]
fn matches_on_refined_sealed_traits() {
    let text = "sealed trait P { type In }
case class A(x: Int) extends P { type In = Int }
case class C(x: Int) extends P { type In = Int }
case class S(x: Int) extends P { type In = String }
def f(x: P { type In = Int }) = x match { case A(_) => 1 }
def g(x: P { type In = Int }) = x match { case A(_) => 1; case C(_) => 2 }
";
    check(text, &["5:32 E029"]);
}

/// `@unchecked` on a selector does not cover the type patterns in an extractor's arguments (E092,
/// #1402).
#[test]
fn unchecked_selectors_do_not_cover_extractor_arguments() {
    let text = "object Ext { def unapply(x: Any): Option[Any] = Some(x) }
def k(x: Any) = (x: @unchecked) match
  case Ext(l: List[Int]) => 1
  case l: List[Int] => 2
  case Ext(l: Set[Int] @unchecked) => 3
  case _ => 4
";
    check(text, &["3:11 E092"]);
}

/// A method reference converted to a single abstract method type whose method takes `using`
/// parameters is warned about where its trait is not `@FunctionalInterface` (#1586).
#[test]
fn method_references_for_single_abstract_methods_with_using_clauses() {
    let text = "import scala.language.implicitConversions
trait S { def go(using a: Int): Int }
given Conversion[Int => Int, S] = f => new S { def go(using a: Int) = f(1) }
def f(x: Int): Int = x
def r(r: S) = r.go(using 2)
val a = r(f)
";
    check(text, &["6:10 -"]);
}

/// An annotation other than `@unchecked` on a selector, and a singleton in its intersection type,
/// make no case unreachable.
#[test]
fn annotated_and_intersected_selectors_reach_their_cases() {
    let text = "import scala.annotation.switch
def kind(c: Char): Int = (c: @switch) match
  case 'a' => 1
  case 'b' | 'c' => 2
  case '\\n' => 3
  case _ => 4
def both(x: Int) =
  val y: x.type & Int = x
  y match { case 1 => 1; case 2 | 3 => 2; case 5 => 6 }
def twice(c: Char): Int = (c: @switch) match
  case 'a' => 1
  case 'b' | 'c' => 2
  case 'b' => 3
  case _ => 4
class note extends annotation.StaticAnnotation
enum E { case P, Q, R }
def open(e: E) = (e: @note) match { case E.P | E.Q => 1 }
sealed trait T
case class A(i: Int) extends T
def product(t: T, u: t.type & A) = u match
  case A(i) => 1
  case _ => 2
def unchecked(e: E) =
  val v: E @unchecked = e
  v match { case E.P | E.Q => 1 }
def ascribed(e: E) = (e: @unchecked) match { case E.P | E.Q => 1 }
def byName(e: => E @unchecked) = e match { case E.P | E.Q => 1 }
object One { def unapply(s: String): Some[Int] = Some(1) }
def extracted(t: String, u: t.type & String) = u match
  case One(i) => 1
  case _ => 2
";
    check(text, &["13:7 E030", "17:18 E029", "22:7 E121", "25:2 E029", "31:7 E121"]);
}
