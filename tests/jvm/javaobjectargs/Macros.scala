import scala.quoted.*

object Shown {
  inline def of[T](inline x: T): String = ${ ofImpl('x) }
  def ofImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] =
    '{ String.valueOf($x) + java.util.Objects.equals($x, 3) }
}
