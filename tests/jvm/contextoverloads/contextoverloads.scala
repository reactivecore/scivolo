import scala.language.experimental.saferExceptions

class Failed extends Exception

trait Ints:
  def of(xs: List[Int]): Int ?=> Int = xs.sum + summon[Int]
  def checked(xs: List[Int]): Int throws Failed = if xs.isEmpty then throw Failed() else xs.head

trait Strings:
  def of(xs: List[String]): String ?=> Int = xs.length + summon[String].length
  def checked(xs: List[String]): String throws Failed = xs.mkString

/** Inherits methods whose erased parameters are the same until their context parameters are added. */
class Both extends Ints, Strings

trait Base:
  def m: String ?=> Int
  def n(x: Int): String ?=> Int = x

class Overloading extends Base:
  def m: String ?=> Int = 1
  def m(x: Int): String ?=> Int = 2
  override def n(x: Int): String ?=> Int = 3
  def n(x: String): String ?=> Int = 4
  def n(x: Int, y: Int): Int = 5

object Exporting:
  private val target = Overloading()
  export target.*
  def m(x: Long): Int ?=> Int = 6

object contextoverloads:
  def main(args: Array[String]): Unit =
    val both = Both()
    given Int = 10
    given String = "abc"
    println((both: Ints).of(List(1, 2)))
    println((both: Strings).of(List("a")))
    try println((both: Ints).checked(Nil))
    catch case _: Failed => println("failed")
    try println((both: Strings).checked(List("a", "b")))
    catch case _: Failed => println("failed")
    val o = Overloading()
    println(((o: Base).m, o.m(1), (o: Base).n(1), o.n(""), o.n(1, 2)))
    println((Exporting.m, Exporting.m(1L), Exporting.n("")))
