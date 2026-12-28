import scala.quoted.*

class K:
  opaque type O = Int
  def s(using Quotes): String =
    (Type.of[O] match { case '[Int] => "int"; case _ => "opaque" }) + " " + Type.show[O] + " " + Type.show[List[O]]
trait Tr:
  opaque type O = String
  def s(using Quotes): String = Type.show[O] + Type.show[Option[this.O]]
object TrO extends Tr
object M:
  def pI(using Quotes): Expr[String] =
    Expr(new K().s + " " + TrO.s + " " + Type.show[TrO.O])
  inline def p: String = ${ pI }
