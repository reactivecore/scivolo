import scala.deriving.Mirror
import scala.reflect.ClassTag
import scala.util.NotGiven

case class P(a: Int)

trait Show[T]:
  def show: String

object Show:
  given plain: [T] => NotGiven[Mirror.Of[T]] => Show[T] = new Show[T] { def show = "plain" }
  given option: [T] => (s: Show[T], m: Mirror.Of[T]) => Show[Option[T]] =
    new Show[Option[T]] { def show = "option of " + s.show }

object notgivenmirrors:
  def main(args: Array[String]): Unit =
    println(summon[NotGiven[Mirror.Of[P]]] == NotGiven.value)
    println(summon[NotGiven[Mirror.ProductOf[P]]] == NotGiven.value)
    println(summon[NotGiven[Mirror.Of[Option[String]]]] == NotGiven.value)
    println(summon[Mirror.Of[P]].fromProduct(Tuple1(1)))
    println(summon[Show[Option[String]]].show)
    println(summon[Show[Option[P]]].show)
    println(compiletime.testing.typeChecks("summon[NotGiven[ClassTag[Int]]]"))
