import scala.quoted.*

object Quoting:
  inline def plusOne(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + 1 }
  inline def checkedTwice(x: Expr[Int])(using Quotes): Expr[Int] = '{ assert($x > 0); Twice.of($x) }

object Twice:
  inline def of(i: Int): Int = i * 2
