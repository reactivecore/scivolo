import scala.quoted.*

object Quoting:
  inline def plusOne(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + 1 }
