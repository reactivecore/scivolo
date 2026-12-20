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
object mirrormisfits {
  type Pair = Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, Int) }
  def none(using NotGiven[Pair]): String = "none"
  def main(args: Array[String]): Unit = {
    println(new Codec[(Int, Int, String)].as[Foo])
    println(new Codec[(Int, Int, Unit, String)].as[Foo])
    println(none)
  }
}
