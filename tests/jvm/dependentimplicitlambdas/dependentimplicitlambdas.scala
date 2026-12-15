import scala.deriving.Mirror

@FunctionalInterface
trait ToTuple[E, T] extends (E => Option[T])

object ToTuple:
  implicit def productToTuple[T <: Product](using m: Mirror.ProductOf[T]): ToTuple[T, m.MirroredElemTypes] =
    (x => Some(Tuple.fromProductTyped(x)))

case class Coffee(name: String, price: Int)

object Test:
  def main(args: Array[String]): Unit =
    println(summon[ToTuple[Coffee, (String, Int)]].apply(Coffee("a", 2)))
