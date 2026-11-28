import scala.quoted.*

object IncImpl:
  def inc(x: Expr[Int])(using Quotes): Expr[Int] = Quoting.plusOne(x)
  def twice(x: Expr[Int])(using Quotes): Expr[Int] = Quoting.checkedTwice(x)

object IncMac:
  inline def inc(inline x: Int): Int = ${ IncImpl.inc('x) }
  inline def twice(inline x: Int): Int = ${ IncImpl.twice('x) }
