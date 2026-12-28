import scala.quoted.*

object M:
  opaque type Box[A] = List[A]
  opaque type Up <: Int = Int
  opaque type F = [X] =>> Option[X]
  object Up:
    def pu(using Quotes): String = Type.of[Up] match { case '[Int] => "int " + Type.show[Up]; case _ => "opaque " + Type.show[Up] }
  object In:
    opaque type Deep = Up
    type Al = Box[Deep]
    def s(using Quotes): String = Type.show[Deep] + " " + Type.show[Al] + " " + Type.show[Box[Up]]
  def pI(using Quotes): Expr[String] =
    val a = Type.of[Box[Int]] match { case '[List[t]] => "list " + Type.show[t]; case _ => "opaque" }
    Expr(List(a, Type.show[Box[String]], Type.show[F[Int]], Up.pu, In.s, Type.show[In.Deep], gen[Up], gen2[Int]).mkString(" | "))
  def gen[T: Type](using Quotes): String = Type.show[Box[T]] + Type.show[Map[T, Box[T]]]
  def gen2[T: Type](using Quotes): String = Type.of[Box[T]] match { case '[List[T]] => "same"; case _ => "other" }
  inline def p: String = ${ pI }
