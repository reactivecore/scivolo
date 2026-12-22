use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

fn universe() -> Option<Universe> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    Some(Universe::open(&jars).unwrap())
}

/// The warnings of compiling `text` alone, each as its line and message.
fn warnings(u: &mut Universe, text: &str) -> Vec<(usize, String)> {
    let source = SourceFile::new("case.scala", text);
    let (_, diags) = lower::compile_with(u, &source, Config::from_options(&[]), None).unwrap();
    let line = |d: &syntax::diag::Diagnostic| text[..d.start as usize].matches('\n').count() + 1;
    diags.items.iter().map(|d| (line(d), d.message.clone())).collect()
}

/// The diagnostics a run with compiler options `options` shows of `text`, in a universe of its own,
/// each as its code and message, and the refusal of fatal warnings.
fn shown(options: &[&str], text: &str) -> (Vec<String>, Option<&'static str>) {
    let options = lower::Options::checked(options).unwrap();
    let source = SourceFile::new("case.scala", text);
    let compiled = lower::compile_with(&mut universe().unwrap(), &source, options.config, None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));
    let shown = options.shown_warnings(diags, std::slice::from_ref(&source));
    let code = |d: &syntax::diag::Diagnostic| d.id.map_or("-".into(), |id| id.code.to_string());
    let messages = shown.items.iter().map(|d| format!("{} {}", code(d), d.message)).collect();
    (messages, options.fatal_refusal(&shown))
}

#[test]
fn nowarn_silences_the_warnings_of_its_definition_or_expression() {
    if universe().is_none() {
        return;
    }
    let unchecked = "import scala.annotation.nowarn
object Warned { @nowarn def g(x: Any) = x match { case l: List[Int] => 1; case _ => 2 } }
object Annotated { def h(x: Any) = (x match { case l: List[Int] => 1; case _ => 2 }): @nowarn(\"id=E092\") }
";
    assert_eq!(shown(&["-Werror"], unchecked), (Vec::new(), None));
    let unused = "import scala.annotation.nowarn\nobject Warned { @nowarn(\"cat=deprecation\") def f = 1 }\n";
    assert_eq!(shown(&["-Werror", "-Wunused:nowarn"], unused), (Vec::new(), None));
    let in_type = "import scala.annotation.nowarn\nobject Warned { def f: Unit = { 1: Int @nowarn; () } }\n";
    let warning = "E129 A pure expression does nothing in statement position";
    assert_eq!(shown(&[], in_type).0, [warning]);
    let constant = "import scala.annotation.nowarn
object Warned { final val F = \"id=E129\"; @nowarn(F) def f = 1; @nowarn(\"msg=\\\\Qa.b\\\\E\") def g = 2 }
";
    assert_eq!(shown(&["-Werror"], constant), (Vec::new(), None));
}

#[test]
fn wconf_acts_on_warnings_by_code_category_and_message() {
    if universe().is_none() {
        return;
    }
    let pure = "def f(): Unit = { 1; () }\n";
    let warning = "E129 A pure expression does nothing in statement position";
    assert_eq!(shown(&["-Werror"], pure), (vec![warning.into()], Some(lower::WERROR)));
    assert_eq!(shown(&["-Werror", "-Wconf:id=E129:s"], pure), (Vec::new(), None));
    assert_eq!(shown(&["-Werror", "-Wconf:msg=pure expression:i"], pure).1, None);
    assert_eq!(shown(&["-Wconf:name=PureExpressionInStatementPosition:e"], pure).1, Some(lower::WCONF_ERROR));
    let unchecked = "object Warned { def g(x: Any) = x match { case l: List[Int] => 1; case _ => 2 } }\n";
    assert_eq!(shown(&["-Werror", "-Wconf:cat=unchecked:s"], unchecked), (Vec::new(), None));
}

#[test]
fn for_comprehensions_with_val_definitions_over_overloaded_maps_warn() {
    let Some(mut u) = universe() else { return };
    let text = "def f(x: Int): (Int, Int) = (1, x)
val result: Iterable[(Int, Int)] =
  for
    (k, v) <- Map(1 -> 1, 2 -> 1, 3 -> 1)
    x      = k + v
    (a, b) = f(x)
    (y, z) <- Map(42 -> 27)
  yield (a+y, b+z)
val one = for (k, v) <- Map(1 -> 1); x = k; (y, z) <- Map(2 -> 3) yield x
val list = for k <- List(1); x = k; y = x; z <- List(2) yield y + z
val last = for (k, v) <- Map(1 -> 1); x = k; y = v yield (x, y)
";
    let message = "For comprehension with multiple val assignments may change result type in 3.8";
    assert_eq!(warnings(&mut u, text), [(3, message.to_owned()), (11, message.to_owned())]);
}

#[test]
fn matches_that_may_not_be_exhaustive_warn_with_their_counterexamples() {
    let sealed = "sealed trait T
case class A() extends T
case class B() extends T
object M { def f(t: T): Int = t match { case A() => 1 } }
";
    let warning = "E029 match may not be exhaustive.\n\nIt would fail on pattern case: B()";
    assert_eq!(shown(&["-Werror"], sealed), (vec![warning.into()], Some(lower::WERROR)));
    let Some(mut u) = universe() else { return };
    let text = "sealed trait S
case class A(x: Int) extends S
case object B extends S
final case class C(s: S, o: Option[Int]) extends S
enum Color { case Red, Green; case Rgb(r: Int) }
object M {
  def p1(s: S) = s match { case A(_) => 1; case C(A(_), _) => 3 }
  def p2(o: Option[S]) = o match { case Some(B) => 1; case None => 2 }
  def p3(t: (Boolean, Boolean)) = t match { case (true, _) => 1; case (_, false) => 2 }
  def p4(c: Color) = c match { case Color.Red => 1; case Color.Rgb(_) => 2 }
  def p5(l: List[Int]) = l match { case h :: t => 1 }
  def p6(o: Option[Option[Int]]) = o match { case Some(None) => 1; case None => 2 }
  val f: S => Int = { case A(_) => 1 }
}
";
    let fails =
        |cases: &str| format!("match may not be exhaustive.\n\nIt would fail on pattern case: {cases}");
    let expected = [
        (7, fails("B, C(B, _), C(C(_, _), _)")),
        (8, fails("Some(A(_)), Some(C(_, _))")),
        (9, fails("(false, true)")),
        (10, fails("Green")),
        (11, fails("Nil")),
        (12, fails("Some(Some(_))")),
        (13, fails("B, C(_, _)")),
    ];
    assert_eq!(warnings(&mut u, text), expected);
}

#[test]
fn exhaustive_partial_and_gadt_matches_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.util.{Try, Success, Failure}
sealed trait S
case class A(x: Int) extends S
case object B extends S
sealed trait Expr[T]
case class IntE(i: Int) extends Expr[Int]
case class BoolE(b: Boolean) extends Expr[Boolean]
object M {
  def a1(xs: List[S]) = xs.collect { case A(x) => x }
  def a2(xs: List[S]) = xs.collect(x => x match { case B => 1 })
  def a3[T](o: Option[T]) = o match { case Some(x) => 1; case None => 2 }
  def a4(e: Either[Int, String]) = e match { case Left(a) => 1; case Right(b) => 2 }
  def a5(t: Try[Int]) = t match { case Success(v) => v; case Failure(e) => 0 }
  def a6(x: Int | String) = x match { case _: Int => 1; case _: String => 2 }
  def a7(e: Expr[Int]) = e match { case IntE(_) => 1 }
  def a10(o: Option[Option[Nothing]]) = o match { case Some(None) => 1; case None => 2 }
  def a11(s: S) = (s: @unchecked) match { case A(_) => 1 }
  def a12(s: Seq[Int]) = s match { case Seq(a) => 1 }
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn matches_with_uninhabited_fields_and_product_extractors_warn_as_dotty() {
    let Some(mut u) = universe() else { return };
    let text = "sealed trait Coverage
sealed abstract case class Range(min: Double, max: Double) extends Coverage
case object Empty extends Coverage
enum Eq[A, B] { case Refl[A]() extends Eq[A, A] }
enum T[A] { case S(witness: Eq[A, String]); case I(witness: Eq[A, Int]) }
final case class Pair(a: Int, b: Int)
object Unpack { def unapply(e: Pair): (a: Int, b: Int) = (e.a, e.b) }
object M {
  def mk(min: Double, max: Double): Coverage = if min < max then new Range(min, max) {} else Empty
  def meth(c1: Coverage, c2: Coverage): Coverage = (c1, c2) match {
    case (Empty, _) => Empty
    case (_, Empty) => Empty
    case (Range(a1, b1), Range(a2, b2)) => mk(a1 max a2, b1 min b2)
  }
  def test(tagged: T[Int]): Int = tagged match { case T.I(Eq.Refl()) => 0 }
  def unpack(p: Pair) = p match { case Unpack(_, _) => 1 }
  def w(x: W[Int]): Int = x match { case B1(Eq.Refl()) => 0 }
  def raw(n: Nd | Null): Int = n match { case null => 0; case _: RB @unchecked => 1; case _: LL @unchecked => 2 }
}
sealed abstract class Nd
final class RB[K](k: K) extends Nd
final class LL[K](k: K) extends Nd
sealed trait W[A]
case class A1[A](w: Eq[A, String]) extends W[A]
case class B1[A](w: Eq[A, Int]) extends W[A]
case class C1[A](w: Eq[A, Int]) extends W[A]
";
    let warning = "match may not be exhaustive.\n\nIt would fail on pattern case: C1(_)";
    assert_eq!(warnings(&mut u, text), [(17, warning.to_owned())]);
}

#[test]
fn matches_on_aliased_patterns_and_explicit_nulls_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "//> using options -Yexplicit-nulls
class C[K, V](m: scala.collection.mutable.Map[K, (Int, V)]) {
  private type LA = C.LL[K, V]
  def find(k: K): C.Node | Null = null
  def h(key: K): Int = m.getOrElse(key, null) match {
    case (o, v) => 1
    case null => 0
  }
  def get(key: K): V = find(key) match {
    case null => ???
    case nd => nd match {
      case nd: LA @unchecked => nd.value
      case nd: C.RB[K, V] @unchecked => nd.value
    }
  }
}
object C {
  sealed abstract class Node
  final class RB[K, V](var value: V) extends Node
  final class LL[K, V](var value: V) extends Node
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn null_patterns_cover_the_null_of_a_union() {
    let Some(mut u) = universe() else { return };
    let text = "object M {
  def a(x: Int | Null): Int = x match { case i: Int => i; case null => 0 }
  def b(x: Boolean | Null): Int = x match { case true => 1; case false => 0; case null => 2 }
  def c(x: Int | Null): Int = x match { case i: Int => i }
}
";
    let warning = "match may not be exhaustive.\n\nIt would fail on pattern case: _: Null";
    assert_eq!(warnings(&mut u, text), [(4, warning.to_owned())]);
}

#[test]
fn matches_on_children_with_higher_kinded_parameters_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "sealed trait Cmd
case class HK[F[_]](f: F[Int]) extends Cmd
case object Ob extends Cmd
object M {
  def a(x: Cmd): Int = x match { case HK(_) => 1; case Ob => 2 }
  def b(x: (Cmd, Boolean)): Int = x match { case (_: HK[?], _) => 1; case (Ob, _) => 2 }
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn failed_primitive_conversions_warn_with_the_source_type() {
    let Some(mut u) = universe() else { return };
    let source = "type B = Boolean\nobject O { def f(b: B): Int = b.asInstanceOf[Int]; def g = ().asInstanceOf[Char] }";
    let source = SourceFile::new("case.scala", source);
    let (_, diags) = lower::compile_with(&mut u, &source, Config::from_options(&[]), None).unwrap();
    let messages: Vec<&str> = diags.items.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "conversion from B to Int will always fail at runtime.",
            "conversion from Unit to Char will always fail at runtime."
        ]
    );
}
