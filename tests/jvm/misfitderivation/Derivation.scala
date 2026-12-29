// A derivation as ZIO's `DeriveDiff` with Magnolia, searched by a macro as `assertTrue` searches it: a
// field without an instance fails the derivation, and the search takes the fallback (#1509).
package misfitderivation

import scala.compiletime.*
import scala.deriving.Mirror
import scala.quoted.*

trait Diff[-A] { def diff(x: A, y: A): String }
object Diff {
  implicit val string: Diff[String] = (x, y) => "string"
  implicit def anyVal[A <: AnyVal]: Diff[A] = (x, y) => "value"
  implicit def list[A](implicit d: Diff[A]): Diff[List[A]] = (x, y) => "list"
  implicit def option[A](implicit d: Diff[A]): Diff[Option[A]] = (x, y) => "option"
}

trait Optional[A] { def value: Option[A] }
object Optional extends LowOptional {
  implicit def some[A](implicit a: A): Optional[A] = new Optional[A] { val value = Some(a) }
}
trait LowOptional {
  implicit def none[A]: Optional[A] = new Optional[A] { val value = None }
}

trait Derivation {
  inline def parts[T <: Tuple]: List[() => Diff[Any]] = inline erasedValue[T] match {
    case _: EmptyTuple => Nil
    case _: (h *: t) =>
      val part = () => summonInline[Diff[h]].asInstanceOf[Diff[Any]]
      part :: parts[t]
  }
  def product[A](parts: List[() => Diff[Any]]): Diff[A] = (x, y) => {
    def fields(a: A) = a.asInstanceOf[Product].productIterator.toList
    parts.zip(fields(x).zip(fields(y))).map { case (d, (a, b)) => d().diff(a, b) }.mkString("(", ", ", ")")
  }
  def sum[A](ordinal: A => Int, parts: List[() => Diff[Any]]): Diff[A] =
    (x, y) => if (ordinal(x) == ordinal(y)) parts(ordinal(x))().diff(x, y) else "different"
  inline def derived[A](using m: Mirror.Of[A]): Diff[A] = inline m match {
    case s: Mirror.SumOf[A]     => sum[A](s.ordinal(_), parts[s.MirroredElemTypes])
    case p: Mirror.ProductOf[A] => product[A](parts[p.MirroredElemTypes])
  }
}
object DeriveDiff extends Derivation {
  implicit inline def gen[A: Mirror.Of]: Diff[A] = derived[A]
}

object Smart {
  inline def compare[A](x: A, y: A): String = ${ impl('x, 'y) }

  def impl[A: Type](x: Expr[A], y: Expr[A])(using Quotes): Expr[String] =
    Expr.summon[Optional[Diff[A]]] match {
      case Some(o) => '{ $o.value.fold("no diff")(_.diff($x, $y)) }
      case None    => '{ "no optional" }
    }
}
