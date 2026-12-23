import scala.quoted.*

object Shared {
  transparent inline def direct(inline x: Any)(using q: Quotes): String =
    '{ 1 } match {
      case '{ 1 } => "one"
      case _      => "other"
    }

  transparent inline def kind(e: Expr[Any])(using q: Quotes): String =
    e match {
      case '{ ($s: String).length } => "length of " + s.show
      case '{ $x: Int }             => "int " + x.show
      case '{ $y: t }               => "other " + Type.show[t]
    }
}

object Macros {
  def directImpl(using Quotes): Expr[String] = Expr(Shared.direct(0))
  inline def direct: String = ${ directImpl }

  def kindImpl(e: Expr[Any])(using Quotes): Expr[String] = Expr(Shared.kind(e))
  inline def kind(inline e: Any): String = ${ kindImpl('e) }
}
