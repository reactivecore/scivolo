import scala.quoted.*

object S:
  opaque type O = Int
  inline def sh(using Quotes): String = Type.show[O]
  inline def shl(using Quotes): String = Type.show[List[O]]
  inline def mat(using Quotes): String = Type.of[O] match { case '[Int] => "int"; case _ => "opaque" }
  inline def ex(using Quotes): Expr[Any] = '{ val x: O = 1; x + 1 }
  def in(using Quotes): String = sh + shl + mat + ex.show
object M:
  def pI(using Quotes): Expr[String] = Expr(S.in + " | " + S.sh + S.shl + S.mat + S.ex.show)
  inline def p: String = ${ pI }
