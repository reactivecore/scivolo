import scala.quoted.*

object M:
  opaque type OpI = Int
  def pI(using Quotes): Expr[String] =
    val r = Type.of[OpI] match { case '[Int] => "int"; case _ => "opaque" }
    Expr(r + " " + Type.show[OpI] + " " + Type.show[List[OpI]])
  inline def p: String = ${ pI }
