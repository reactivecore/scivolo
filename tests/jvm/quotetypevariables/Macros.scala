import scala.deriving.Mirror
import scala.quoted.*

trait Consumer[-A]
class Wrap[F[_]]

object Macros {
  inline def consumed(inline x: Any): String = ${ consumedImpl('x) }
  def consumedImpl(x: Expr[Any])(using Quotes): Expr[String] = x match {
    case '{ type t; $c: Consumer[`t`] } => Expr("consumes " + Type.show[t])
    case _                              => Expr("other")
  }

  inline def option(inline x: Any): String = ${ optionImpl('x) }
  def optionImpl(x: Expr[Any])(using Quotes): Expr[String] = x match {
    case '{ type t <: Seq[Int]; $o: Option[`t`] } => Expr("option of " + Type.show[t])
    case '{ type t; $o: Option[`t`] }             => Expr("any option of " + Type.show[t])
    case _                                        => Expr("other")
  }

  inline def pair(inline x: Any): String = ${ pairImpl('x) }
  def pairImpl(x: Expr[Any])(using Quotes): Expr[String] = x match {
    case '{ type t; type u <: AnyRef; ($a: Map[`t`, `u`], $b: List[t]) } =>
      Expr(Type.show[t] + " to " + Type.show[u])
    case _ => Expr("other")
  }

  inline def element[T]: String = ${ elementImpl[T] }
  def elementImpl[T: Type](using Quotes): Expr[String] = Type.of[T] match {
    case '[type a <: AnyVal; List[a]] => Expr("values " + Type.show[a])
    case _                            => Expr("other")
  }

  inline def applied[T]: String = ${ appliedImpl[T] }
  def appliedImpl[T: Type](using Quotes): Expr[String] = Type.of[T] match {
    case '[type f[x]; f[Int]] => Expr("applied " + Type.show[f])
    case _                    => Expr("other")
  }

  inline def wrapped[T]: String = ${ wrappedImpl[T] }
  def wrappedImpl[T: Type](using Quotes): Expr[String] = Type.of[T] match {
    case '[type f[x]; (Wrap[f], f[Int])]   => Expr("both " + Type.show[f])
    case '[type f[x]; Wrap[f]]             => Expr("wrapped " + Type.show[f])
    case '[type f[x] >: Some[x]; f[Int]]   => Expr("lower " + Type.show[f])
    case _                                 => Expr("other")
  }

  inline def fields[S]: String = ${ fieldsImpl[S] }
  def fieldsImpl[S: Type](using Quotes): Expr[String] = Expr.summon[Mirror.ProductOf[S]] match {
    case Some('{ type a <: Tuple; $m: Mirror.ProductOf[S] { type MirroredElemTypes = `a` } }) =>
      Expr("fields " + Type.show[a])
    case _ => Expr("no product")
  }
}
