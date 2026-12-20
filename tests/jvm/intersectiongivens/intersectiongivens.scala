import scala.compiletime.testing.typeCheckErrors
import scala.language.implicitConversions

trait Order[A]
trait Hash[A]
object Order {
  implicit def forUnit: Order[Unit] & Hash[Unit] = new Order[Unit] with Hash[Unit] {}
}
final class Ops[E](val e: E) {
  def narrow[A](implicit ev: A <:< E): String = "narrowed"
}
trait Marker
object Marker {
  implicit val toLength: Conversion[String, Wrapped] & Marker = new Conversion[String, Wrapped] with Marker {
    def apply(s: String) = new Wrapped(s.length)
  }
}
class Wrapped(val n: Int)

object Intersectiongivens {
  import Marker.toLength

  def main(args: Array[String]): Unit = {
    implicit val order: Order[String] = new Order[String] {}
    val ops = new Ops[Int](1)
    typeCheckErrors("ops.narrow[String]").foreach(e => println(e.message))
    println(ops.narrow[Int])
    val w: Wrapped = "four"
    println(w.n)
    println("abc".n)
  }
}
