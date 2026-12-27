import scala.quoted.*

object S:
  opaque type O = Int
  opaque type B[A] <: Seq[A] = List[A]
  type Al = O
  object N:
    opaque type D = O
  def o: O = 5
object M:
  import S.*
  def chk[T: Type](using Quotes): String = (Type.of[T] match { case '[Int] => "int"; case '[Seq[t]] => "seq " + Type.show[t]; case _ => "opaque" }) + " " + Type.show[T]
  def pI[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val e = '{ val x: O = S.o; val l = List[S.O](x); l.toString }
    Expr(List(chk[O], chk[B[O]], chk[Al], chk[N.D], chk[T], TypeRepr.of[O] =:= TypeRepr.of[Int], TypeRepr.of[O] <:< TypeRepr.of[Int], e.show).mkString(" | "))
  inline def p[T]: String = ${ pI[T] }
