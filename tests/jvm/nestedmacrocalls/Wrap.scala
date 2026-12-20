import scala.quoted.*
object Wrap {
  inline def plain(inline x: Int): Int = ${ added('x) }
  def added(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + 1 }
}
