import scala.quoted.*

object Macros {
  inline def negated(inline n: Int): Int = ${ negatedImpl('n, '{ throw new ArithmeticException("overflow") }) }
  def negatedImpl(n: Expr[Int], fallback: Expr[Any])(using Quotes): Expr[Int] =
    '{ val z = $n; if (z == Int.MinValue) $fallback else -z }.asExprOf[Int]

  inline def named(inline n: Int): String = ${ namedImpl('n, '{ "many" }) }
  def namedImpl(n: Expr[Int], other: Expr[Any])(using Quotes): Expr[String] =
    '{ $n match { case 0 => "none"; case 1 => "one"; case _ => $other } }.asExprOf[String]

  inline def parsed(inline s: String): Int = ${ parsedImpl('s, '{ -1 }) }
  def parsedImpl(s: Expr[String], failed: Expr[Any])(using Quotes): Expr[Int] =
    '{ try $s.toInt catch { case _: NumberFormatException => $failed } }.asExprOf[Int]
}
