import scala.deriving.Mirror
import scala.reflect.{ClassTag, TypeTest}
import scala.util.NotGiven

case class Q(a: Int)

object synthintersections:
  def absent[T](using n: NotGiven[T] = null): Boolean = n != null
  def given_[T](using x: T): T = x

  def main(args: Array[String]): Unit =
    println("ClassTag[Int] & Serializable " + absent[ClassTag[Int] & Serializable])
    println("Serializable & ClassTag[Int] " + absent[Serializable & ClassTag[Int]])
    println("ClassTag[Int] & Runnable " + absent[ClassTag[Int] & Runnable])
    println("ClassTag[Int] { type X = Int } " + absent[ClassTag[Int] { type X = Int }])
    println("TypeTest[Any, String] & Serializable " + absent[TypeTest[Any, String] & Serializable])
    println("ValueOf[3] & AnyVal " + absent[ValueOf[3] & AnyVal])
    println("ValueOf[3] & Serializable " + absent[ValueOf[3] & Serializable])
    println("CanEqual[Int, Int] & Serializable " + absent[CanEqual[Int, Int] & Serializable])
    println("Manifest[Int] & Serializable " + absent[Manifest[Int] & Serializable])
    println("Mirror.ProductOf[Q] & Serializable " + absent[Mirror.ProductOf[Q] & Serializable])
    println("Mirror.Of[Q] " + absent[Mirror.Of[Q]])
    println(summon[ClassTag[Int] & Serializable])
    println(summon[Serializable & ClassTag[String]])
    println(summon[ValueOf[3] & AnyVal].value)
    println(given_[TypeTest[Any, String] & Serializable].unapply("s"))
    println(summon[Manifest[Int] & Serializable])
    println(compiletime.testing.typeChecks("summon[ClassTag[Int] & Runnable]"))
    println(compiletime.testing.typeChecks("summon[ClassTag[Int] { type X = Int }]"))
    println(compiletime.testing.typeChecks("summon[Mirror.ProductOf[Q] & Serializable]"))
    println(compiletime.testing.typeChecks("summon[CanEqual[Int, Int] & Serializable]"))
    println(compiletime.testing.typeChecks("summon[ValueOf[3] & Serializable]"))
