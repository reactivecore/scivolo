import scala.quoted.*

object Macros {
  inline def fail(inline x: Any): Int = ${ failImpl('x) }
  transparent inline def tfail(inline x: Any): Int = ${ failImpl('x) }
  def failImpl(x: Expr[Any])(using Quotes): Expr[Int] =
    quotes.reflect.report.errorAndAbort("no such thing")

  extension (inline sc: StringContext) inline def checked(inline args: Any*): String = ${ checkedImpl('sc) }
  def checkedImpl(sc: Expr[StringContext])(using Quotes): Expr[String] = {
    val parts = sc match { case '{ StringContext(${ Varargs(ps) }*) } => ps.map(_.valueOrAbort) }
    if (parts.forall(_.startsWith("/"))) Expr(parts.mkString)
    else {
      quotes.reflect.report.error("Invalid literal")
      '{ null }
    }
  }
}
