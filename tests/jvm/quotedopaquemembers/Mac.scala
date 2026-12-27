import scala.quoted.*

trait Tr:
  opaque type O = String
  opaque type P[X] <: Iterable[X] = List[X]
  def s(using Quotes): String = Type.show[O] + Type.show[P[O]]
class X extends Tr:
  def t(using Quotes): String = Type.show[List[Int]]
object XO extends Tr:
  opaque type Q = Int
  def t(using Quotes): String = Type.show[Q]
object M:
  opaque type Rec = List[Any]
  object Rec:
    def apply(l: List[Any]): Rec = l
    given conv: Conversion[Rec, List[Any]] = identity
    def s(using Quotes): String = Type.show[Conversion[Rec, Int]]
  inline def tpe[T](using Type[T], Quotes): String = Type.show[(T, Rec)]
  def pI(using Quotes): Expr[String] =
    object Loc:
      type L = Rec
      def s(using Quotes): String = Type.show[L]
    Expr(List(new X().s, new X().t, XO.t, XO.s, Rec.s, Loc.s, tpe[Rec], tpe[Option[Rec]]).mkString(" | "))
  inline def p: String = ${ pI }
