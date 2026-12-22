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
