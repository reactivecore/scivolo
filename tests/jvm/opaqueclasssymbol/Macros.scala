import scala.quoted.*
object T:
  def f[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[X].classSymbol.map(_.name).toString)
  inline def m[X]: String = ${ f[X] }
