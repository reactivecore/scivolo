import scala.quoted.*

object M:
  opaque type O = Int
  opaque type Fn[-A, +B] = A => B
  class In:
    def s(using Quotes): String = Type.show[O] + Type.show[Fn[O, O]]
    object Deep { def s(using Quotes): String = Type.show[(O, Fn[O, O])] }
  trait HasT[T]:
    def ty(using Quotes): Type[T]
  object HI extends HasT[O]:
    def ty(using Quotes): Type[O] = Type.of[O]
  given tO(using Quotes): Type[Option[O]] = Type.of[Option[O]]
  case class W(o: O, l: List[O])
  type R = { type X = O; def m(o: O): O }
  def pI(using Quotes): Expr[String] =
    val f = (x: Int) => Type.show[Array[O]]
    def loc[T <: O: Type]: String = Type.show[T] + Type.show[List[T]]
    Expr(List(new In().s, new In().Deep.s, f(1), HI.ty match { case '[Int] => "int"; case _ => "op" }, loc[O], Type.show[O => O], Type.show[O | String], Type.show[R], Type.show[W], Type.show[[X] =>> Map[X, O]]).mkString(" | "))
  inline def p: String = ${ pI }
