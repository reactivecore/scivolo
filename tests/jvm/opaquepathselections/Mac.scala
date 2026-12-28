import scala.quoted.*
object M:
  inline def inc[X](x: X): Int = ${ incI('x) }
  def incI[X: Type](x: Expr[X])(using Quotes): Expr[Int] = x match
    case '{ $y: Int } => '{ $y + 1 }
    case _ => '{ -1 }
