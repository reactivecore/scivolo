import scala.compiletime.*

case class Box[T](value: T)
case class Two[A, B](first: A, second: B)

inline def shape(inline x: Any): String = inline x match
  case Box(Box(Box(1)))            => "three boxes"
  case Box(Box(s: String))         => "string in two boxes"
  case Two(Box(a: Int), b: String) => "box and string"
  case Two(Two(1, b), c)           => "pair in a pair"

trait Codec[T]:
  def name: String
trait Fallback:
  given fallback[T]: Codec[T] = new Codec[T] { def name = "fallback" }
object Codec extends Fallback:
  inline given text: Codec[String] = new Codec[String] { def name = shape(Box(Box("s"))) }
  inline given number: Codec[Int] = new Codec[Int] { def name = shape(Two(Two(1, 2), 3)) }
  inline given flag: Codec[Boolean] = new Codec[Boolean] { def name = shape(Box(2)) }

inline def name[T]: String = summonInline[Codec[T]].name

object nestedextractors:
  def main(args: Array[String]): Unit =
    println(shape(Box(Box(Box(1)))))
    println(shape(Two(Box(1), "b")))
    println(name[String])
    println(name[Int])
    println(name[Boolean])
