use std::path::Path;
use syntax::diag::ErrorMessageId;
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

/// The E198 warnings shown on compiling `text` alone under `options`, each as dotty prints its position:
/// the 1-based line and the 0-based column of its point, and its message.
fn unused(options: &[&str], text: &str) -> Vec<(usize, usize, String)> {
    let mut u = universe().unwrap();
    let source = SourceFile::new("case.scala", text);
    let options = lower::Options::checked(options).unwrap();
    let (_, diags) = lower::compile_with(&mut u, &source, options.config, None).unwrap();
    let diags = options.shown_warnings(diags, std::slice::from_ref(&source));
    let e198 = diags.items.iter().filter(|d| d.id.is_some_and(|id| id.code == ErrorMessageId::UnusedSymbol));
    e198.map(|d| {
        let at = d.offset.unwrap() as usize;
        let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        (text[..at].matches('\n').count() + 1, at - line_start, d.message.clone())
    })
    .collect()
}

fn at(line: usize, column: usize) -> (usize, usize, String) {
    (line, column, "unused import".to_owned())
}

#[test]
fn an_unused_import_warns() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.collection.mutable\nobject M { def f: Int = 1 }\n";
    assert_eq!(unused(&["-Wunused:imports"], text), [at(1, 24)]);
    assert_eq!(unused(&[], text), []);
    assert_eq!(unused(&["-Wunused:linted"], text), [at(1, 24)]);
}

#[test]
fn an_import_named_by_the_type_of_a_selectable_field_is_used() {
    if universe().is_none() {
        return;
    }
    let text = include_str!("unused/selectable_field.scala");
    assert_eq!(unused(&["-Wunused:imports"], text), []);
}

#[test]
fn an_extension_import_whose_name_a_member_wins_stays_unused() {
    if universe().is_none() {
        return;
    }
    let text = "object syntax {
  extension [A](o: Option[A]) def orElse(other: Option[A]): Option[A] = other
}

final class Opts {
  def orElse(other: Opts): Opts = this
}

object Main {
  import syntax._

  def main(args: Array[String]): Unit = {
    val opts = new Opts().orElse(new Opts())
    println(opts)
  }
}
";
    assert_eq!(unused(&["-Wunused:all"], text), [at(10, 16)]);
}

#[test]
fn imports_count_as_used_by_the_references_they_bind() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.collection.mutable
import scala.collection.immutable.{List as L, Map, Set as _, *}
import scala.concurrent.duration.*
import java.util.{ArrayList, HashMap}
import scala.math.Ordering.Implicits.given
import scala.util.chaining.*

object syntax {
  extension [A](o: Option[A]) def orElse2(other: Option[A]): Option[A] = other
  given Int = 3
}

object Main {
  import syntax.*
  import syntax.given

  def main(args: Array[String]): Unit = {
    val m = mutable.Buffer(1)
    val l: L[Int] = Nil
    val a = new ArrayList[String]()
    println(Some(1).orElse2(None))
    println((m, l, a, summon[Int], 1.pipe(_ + 1)))
  }
}
";
    let expected = [at(2, 46), at(2, 55), at(3, 33), at(4, 29), at(5, 37)];
    assert_eq!(unused(&["-Wunused:imports"], text), expected);
}

#[test]
fn imports_used_by_code_the_typer_leaves_out_or_inlines_are_used() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.compiletime.{summonFrom, summonInline, deferred}
import scala.annotation.unchecked.uncheckedVariance
import scala.language.strictEquality

trait Show[T] { def show(x: T): String }
object Show { given Show[Int] = _.toString }

object Inl {
  inline def show[T](x: T): String = summonInline[Show[T]].show(x)
  inline def any[T](x: T): String = summonFrom {
    case s: Show[T] => s.show(x)
    case _ => \"none\"
  }
}

trait HasShow { given Show[String] = deferred }

case class Box[+A](a: A, n: Int = 1)

enum Color { case Red, Green }

object Eqs { given CanEqual[Color, Color] = CanEqual.derived }

object Main {
  import Eqs.given
  def main(args: Array[String]): Unit =
    println(Inl.show(1) + Inl.any(2) + Box(1) + (Color.Red == Color.Green))
}
";
    assert_eq!(unused(&["-Wunused:imports"], text), []);
    let path = "class C:\n  object N:\n    type U\nobject Test:\n  val c: C = ???\n  import c.N.*\n  def k3: U = ???\n";
    assert_eq!(unused(&["-Wunused:imports"], path), []);
}

#[test]
fn wconf_origin_matches_the_import_of_the_selector() {
    if universe().is_none() {
        return;
    }
    let text = "object Suppressed:\n  val suppressed = 42\nobject Suppressing:\n  import Suppressed.*\n  import scala.collection.{mutable as m}\n  def f = 42\n";
    assert_eq!(unused(&["-Wunused:imports"], text), [at(4, 20), at(5, 35)]);
    assert_eq!(unused(&["-Wunused:imports", "-Wconf:origin=Suppressed.*:s"], text), [at(5, 35)]);
    let renamed = "-Wconf:origin=scala.collection.\\{mutable as m\\}:s";
    assert_eq!(unused(&["-Wunused:imports", renamed], text), [at(4, 20)]);
}

#[test]
fn a_renamed_import_from_an_instance_counts_in_a_subclass() {
    if universe().is_none() {
        return;
    }
    let text = "class Base {
  val pv = 5
  protected val qv = 6
}

class Sub extends Base {
  def a(b: Sub): Int = {
    import b.pv as bpv
    bpv
  }
  def c(b: Sub): Int = {
    import b.qv as bqv
    bqv
  }
}
";
    assert_eq!(unused(&["-Wunused:imports"], text), []);
}

#[test]
fn imports_of_types_tested_by_a_type_test_or_bounding_a_quoted_type_are_used() {
    if universe().is_none() {
        return;
    }
    let tested = "trait A {
  type B
  type C <: B
  given instance: scala.reflect.TypeTest[B, C]
}

def f(a: A, b: a.B): Boolean = {
  import a.C
  b match {
    case _: C => true
    case _ => false
  }
}
";
    assert_eq!(unused(&["-Wunused:imports"], tested), []);
    let quoted = "import scala.quoted.*

object test {
  import scala.concurrent.duration.FiniteDuration

  def applyImpl[A: Type](using Quotes): Expr[Unit] =
    Type.of[A] match { case '[type d <: FiniteDuration; d] => '{ () } }
}
";
    assert_eq!(unused(&["-Wunused:imports"], quoted), []);
}

#[test]
fn definitions_dotty_does_not_report_are_not_reported() {
    if universe().is_none() {
        return;
    }
    let text = "final class Ops(e: Int) extends AnyVal:
  def minus(other: Seq[Int]) = List(1)
class K(k: Int)(s: String = \"*\" * k):
  def use = s
object N:
  def f(x: Int): List[Int] = Nil
  def g(x: Int): Option[Int] = None
  val h = (x: Int, y: Int) ?=> 1
class A(self1: Int):
  def self1(x: Int) = x
trait Tr:
  @volatile private var state = 0
  def bump(): Int = { state += 1; state }
trait Task[V]
trait Scheduled[V <: AnyRef] { self: Task[V] => }
class Marker(s: String) extends scala.annotation.StaticAnnotation
class Main:
  def main(args: Array[String]): Unit = println(1)
trait Face:
  def call(a: Int, b: String): Int
trait Impl:
  self: Face =>
  def call(a: Int, b: String): Int = a
def untuple(t: Tuple) = t match
  case h *: t => 1
  case _ => 0
";
    assert_eq!(unused(&["-Wunused:all"], text), []);
}

fn w(line: usize, column: usize, message: &str) -> (usize, usize, String) {
    (line, column, message.to_owned())
}

#[test]
fn unused_private_members_warn() {
    if universe().is_none() {
        return;
    }
    let text = "class A:
  private def unusedDef = 1
  private def usedDef = 2
  private var unset = 3
  private var written = 4
  private def rec(n: Int): Int = if n == 0 then 0 else rec(n - 1)
  def f: Int = usedDef + unset
  def g(): Unit = written = 1

class D(private val p: Int, q: Int, val r: Int)

trait T:
  @volatile private var state = 0
  def bump(): Int = { state += 1; state }

class S extends Serializable:
  private def writeReplace(): AnyRef = this
";
    let expected = [
        w(2, 14, "unused private member"),
        w(4, 14, "unset private variable, consider using an immutable val instead"),
        w(5, 14, "private variable was mutated but not read"),
        w(6, 14, "unused private member"),
        w(10, 20, "unused private member"),
        w(10, 28, "unused explicit parameter"),
    ];
    assert_eq!(unused(&["-Wunused:all"], text), expected);
    assert_eq!(unused(&["-Wunused:privates"], text), [&expected[..5]].concat());
    assert_eq!(unused(&["-Wunused:imports"], text), []);
}

#[test]
fn unused_locals_warn() {
    if universe().is_none() {
        return;
    }
    let text = "object L:
  def a(): Int =
    val unused = 1
    val used = 2
    var mutated = 3
    mutated = 4
    var unset = 5
    var counter = 0
    counter += 1
    val _ = 6
    object O
    used + unset + counter
  def b(xs: List[Int]): Unit =
    var acc = 0
    for x <- xs do acc = acc + x
    println(acc)
";
    let expected = [
        w(3, 8, "unused local definition"),
        w(5, 8, "local variable was mutated but not read"),
        w(7, 8, "unset local variable, consider using an immutable val instead"),
        w(11, 11, "unused local definition"),
    ];
    assert_eq!(unused(&["-Wunused:locals"], text), expected);
}

#[test]
fn unused_parameters_warn_but_where_dotty_exempts_them() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.annotation.unused
trait Base:
  def m(x: Int): Int
class Impl extends Base:
  def m(x: Int): Int = 2
object P:
  def explicit(x: Int, y: Int): Int = y
  def trivial(x: Int): Int = ???
  def literal(x: Int): Int = 42
  def implicitly(x: Int)(using s: String): Int = x
  def bound[T: Ordering](x: T): T = x
  def annotated(@unused x: Int): Int = x + 1 - x
  def main(args: Array[String]): Unit = println(1)
  def dummy(x: Int)(implicit d: DummyImplicit): Int = x
  val f = (y: Int) => 1
  def refined(f: (x: Int) => Int, g: { def h(k: Int): Int }): Int = f(1) + g.hashCode
extension (s: String) def ext(n: Int): Int = n + 1
class Cls(x: Int, y: Int):
  def use = y
case class CaseCls(a: Int)(b: Int)
class Marker(s: String) extends scala.annotation.StaticAnnotation
";
    let expected = [
        w(7, 15, "unused explicit parameter"),
        w(10, 31, "unused implicit parameter"),
        w(11, 23, "unused implicit parameter"),
        w(15, 11, "unused explicit parameter"),
        w(18, 10, "unused explicit parameter"),
        w(20, 27, "unused explicit parameter"),
    ];
    assert_eq!(unused(&["-Wunused:params"], text), expected);
}

#[test]
fn unused_pattern_variables_warn_but_canonical_names() {
    if universe().is_none() {
        return;
    }
    let text = "case class Pt(x: Int, y: Int)
object Pv:
  def a(p: (Int, Int)): Int = p match
    case (x, y) => x
  def b(p: Pt): Int = p match
    case Pt(x, y) => 1
  def c(o: Option[Int]): Int = o match
    case o @ Some(v) => 1
    case _ => 0
  def d: Int =
    val (k, l) = (1, 2)
    k
  def e(xs: List[Int]): List[Int] =
    for x <- xs yield 1
  def g(o: Any): Int = o match
    case _: List[t] => 1
    case _ => 0
";
    let expected = [
        w(4, 13, "unused pattern variable"),
        w(8, 18, "unused pattern variable"),
        w(11, 12, "unused pattern variable"),
        w(14, 8, "unused pattern variable"),
    ];
    assert_eq!(unused(&["-Wunused:patvars"], text), expected);
    assert_eq!(unused(&["-Wunused:explicits"], text), []);
}

#[test]
fn a_written_type_path_uses_the_import_of_its_type() {
    if universe().is_none() {
        return;
    }
    let text = "object T1 {
  import java.util.ArrayList
  val v = new java.util.ArrayList[String]()
}

object T2 {
  import java.util.HashMap
  val x: java.util.HashMap[String, Int] = null
}

object T3 {
  import scala.collection.mutable.ListBuffer
  def w = scala.collection.mutable.ListBuffer(1)
}
";
    assert_eq!(unused(&["-Wunused:imports"], text), [at(12, 34)]);
}

#[test]
fn of_imports_from_values_of_the_same_singleton_type_the_innermost_is_used() {
    if universe().is_none() {
        return;
    }
    let text = "object O {
  val a = 0
}

object test {
  val O1: O.type = O
  val O2: O.type = O
  import O1.a, O2.a
  println(a)
}
";
    assert_eq!(unused(&["-Wunused:imports"], text), [at(8, 12)]);
}

#[test]
fn a_given_type_a_quote_heals_its_type_with_is_used() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.quoted.*

object M:
  def quoted[R](t: Type[?])(using Quotes): Expr[String] =
    given Type[R] = t.asInstanceOf[Type[R]]
    '{ List.empty[R].toString }
  def typeOf[R](t: Type[?])(using Quotes): Type[R] =
    given Type[R] = t.asInstanceOf[Type[R]]
    Type.of[R]
  def summoned[R](t: Type[?])(using Quotes): Expr[Ordering[R]] =
    given Type[R] = t.asInstanceOf[Type[R]]
    '{ scala.compiletime.summonInline[Ordering[R]] }
  def nested[R](t: Type[?])(using Quotes): Expr[Int] =
    given Type[R] = t.asInstanceOf[Type[R]]
    val e = '{ List.empty[R] }
    '{ $e.size }
  def spliced(x: Expr[Int])(using Quotes): Expr[Int] =
    val y = x
    '{ $y + 1 }
  def unusedGiven[R](t: Type[?])(using Quotes): Expr[Int] =
    given Type[R] = t.asInstanceOf[Type[R]]
    '{ 1 }
  def unusedVal(x: Expr[Int])(using Quotes): Expr[Int] =
    val y = x
    '{ 2 }
  def pattern(x: Expr[Any])(using Quotes): Expr[Int] =
    x match
      case '{ $a: Int } => a
      case _ => '{ 0 }
  inline def show[T](inline x: T): String = ${ showImpl('x) }
  def showImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] =
    val s = Type.show[T]
    '{ ${ Expr(s) } + $x.toString }
";
    let expected = [w(21, 10, "unused local definition"), w(24, 8, "unused local definition")];
    assert_eq!(unused(&["-Wunused:all"], text), expected);
}

#[test]
fn parameters_of_a_method_whose_body_is_of_type_nothing_are_not_reported() {
    if universe().is_none() {
        return;
    }
    let text = "object M:
  def extern: Nothing = throw new Error(\"stub\")
  def f(x: Int): Int = extern
  def g(x: Int): String = extern
  def h(x: Int): Nothing = throw new Error(\"stub\")
";
    assert_eq!(unused(&["-Wunused:all"], text), []);
}

#[test]
fn the_child_annotations_of_a_sealed_class_and_the_self_type_of_an_object_use_imports() {
    if universe().is_none() {
        return;
    }
    let sealed = "package p

import p.Node.Wrapper

sealed trait Node

object Node:
  case class Wrapper(s: String) extends Node
  def wrap(s: String): Node = Wrapper(s)
";
    assert_eq!(unused(&["-Wunused:all"], sealed), []);
    assert_eq!(unused(&["-Wunused:all"], &sealed.replace("sealed ", "")), [at(3, 14)]);
    let own_package = "package a.b

import a.b

object X
";
    assert_eq!(unused(&["-Wunused:all"], own_package), []);
    assert_eq!(unused(&["-Wunused:all"], &own_package.replace("package a.b", "package a.b.c")), []);
    assert_eq!(unused(&["-Wunused:all"], &own_package.replace("object X", "class C")), [at(3, 9)]);
}
