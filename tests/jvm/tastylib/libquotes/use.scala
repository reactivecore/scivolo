import scala.quoted.*

object IncImpl:
  def inc(x: Expr[Int])(using Quotes): Expr[Int] = Quoting.plusOne(x)

object IncMac:
  inline def inc(inline x: Int): Int = ${ IncImpl.inc('x) }
