import scala.deriving.Mirror
import scala.util.NotGiven
type DropUnits[T <: Tuple] <: Tuple = T match {
  case hd *: tl => hd match { case Unit => DropUnits[tl]; case Any => hd *: DropUnits[tl] }
  case EmptyTuple => EmptyTuple
}
trait Iso[A, B] { def name: String }
trait Low {
  inline given units[A <: Tuple, B <: Product](using m: Mirror.ProductOf[B] { type MirroredElemTypes = DropUnits[A] }): Iso[A, B] =
    new Iso[A, B] { def name = "units" }
}
object Iso extends Low {
  given product[A <: Tuple, B <: Product](using m: Mirror.ProductOf[B] { type MirroredElemTypes = A }): Iso[A, B] =
    new Iso[A, B] { def name = "product" }
}
class Codec[A] { def as[B](using iso: Iso[A, B]): String = iso.name }
case class Foo(x: Int, y: Int, s: String)
enum Sum { case A(i: Int); case B }
trait Shown[A] { def name: String }
trait LowShown { given low[A]: Shown[A] = new Shown[A] { def name = "low" } }
object Shown extends LowShown {
  given sum[A](using Mirror.SumOf[A] { type MirroredElemLabels = ("A", "C") }): Shown[A] = new Shown[A] { def name = "sum" }
  given product[A](using Mirror.ProductOf[A] { type MirroredElemLabels = ("a", "b") }): Shown[A] = new Shown[A] { def name = "product" }
}
object mirrormisfits {
  inline def found[T]: Boolean = scala.compiletime.summonFrom { case _: T => true; case _ => false }
  type Pair = Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, Int) }
  def none(using NotGiven[Pair]): String = "none"
  def main(args: Array[String]): Unit = {
    println(new Codec[(Int, Int, String)].as[Foo])
    println(new Codec[(Int, Int, Unit, String)].as[Foo])
    println(none)
    println(summon[Shown[Sum]].name)
    println(summon[Shown[Foo]].name)
    println(found[Mirror.SumOf[Sum] { type MirroredElemTypes = (Int, Int) }])
  }
}
