package pk
import scala.quoted.*

opaque type Top = Int
opaque type TP[A] <: Seq[A] = List[A]
def topI(using Quotes): Expr[String] =
  val r = Type.of[Top] match { case '[Int] => "int"; case _ => "opaque" }
  Expr(r + " " + Type.show[Top] + " " + Type.show[TP[Top]])
inline def top: String = ${ topI }
object Other:
  def oI(using Quotes): Expr[String] =
    val r = Type.of[Top] match { case '[Int] => "int"; case _ => "opaque" }
    Expr(r + " " + Type.show[Top] + " " + Type.show[TP[Top]])
  inline def o: String = ${ oI }
object Comp:
  opaque type C = String
  object C:
    def cI(using Quotes): Expr[String] = Expr(Type.show[C] + Type.show[Option[C]])
  inline def c: String = ${ C.cI }
