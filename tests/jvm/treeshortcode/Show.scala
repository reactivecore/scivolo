import scala.quoted.*

object Show:
  inline def short(inline x: Any): String = ${ shortImpl('x) }
  inline def full(inline x: Any): String = ${ fullImpl('x) }

  def shortImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.asTerm.show(using Printer.TreeShortCode))

  def fullImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.asTerm.show(using Printer.TreeCode))
