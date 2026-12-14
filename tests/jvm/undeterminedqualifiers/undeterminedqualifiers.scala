// An overloaded member of an implicit view's result, of a type still inferred, as the qualifier of
// another extension, as ScalaTest's `future.futureValue should ===(x)`.
import scala.language.implicitConversions

class Timeout(val n: Int)
class Config(val n: Int)
class Later[+T](val value: T)

trait Futures:
  trait Concept[T]:
    def value: T
    def futureValue(timeout: Timeout, other: Timeout)(implicit config: Config): T = value
    def futureValue(timeout: Timeout)(implicit config: Config): T = value
    def futureValue(implicit config: Config): T = value

trait LaterFutures extends Futures:
  implicit val config: Config = new Config(1)
  implicit def convert[T](later: Later[T]): Concept[T] = new Concept[T]:
    def value: T = later.value

trait Equalizer[A]:
  def check(a: A): Boolean

trait Matchers:
  class Wrapper[T](val left: T):
    def should(e: Equalizer[T]): String = s"$left should ${e.check(left)}"
    def should(word: String): String = s"$left should $word"
    def size2: Int = left.toString.length
  implicit def convertToWrapper[T](o: T): Wrapper[T] = new Wrapper[T](o)
  def ===[A](right: A): Equalizer[A] = (a: A) => a == right

object Main extends LaterFutures with Matchers:
  def main(args: Array[String]): Unit =
    val response = new Later[String]("foo")
    println(response.futureValue should ===("foo"))
    println(response.futureValue should ===("bar"))
    println(response.futureValue should "be")
    println(response.futureValue(new Timeout(1)) should ===("foo"))
    println(response.futureValue.size2)
    println(response.futureValue.length)
    println(new Later(List(1, 2)).futureValue.map(_ + 1))
    println(new Later(Some(3)).futureValue should ===(Some(3)))
    println(response.futureValue == "foo")
