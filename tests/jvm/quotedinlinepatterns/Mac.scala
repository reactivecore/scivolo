import scala.quoted.*

object H:
  inline def is[U: Type](x: Expr[Any])(using Quotes): String = x match
    case '{ $y: U } => "is " + Type.show[U]
    case _ => "not " + Type.show[U]
  inline def parts(x: Expr[Any])(using Quotes): String = x match
    case '{ Option($y: Int) } => "option of " + y.show
    case '{ ($y: Int) + 1 } => "successor of " + y.show
    case '{ type t; List[`t`]($y) } => "list of " + Type.show[t]
    case _ => "other"
object M:
  def i[X: Type](x: Expr[X])(using Quotes): Expr[String] =
    Expr(List(H.is[Int](x), H.is[X](x), H.parts(x)).mkString("; "))
  inline def m[X](inline x: X): String = ${ i[X]('x) }
