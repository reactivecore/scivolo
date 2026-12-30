/** A parameter with a `@targetName` keeps its own name at run time, also the class member it makes (#1504). */
import scala.annotation.targetName

class Members(@targetName("v1") private val a: Int, @targetName("w1") var b: Int, @targetName("c1") c: Int) {
  def sum: Int = { b += 1; a + b + c }
}
case class Pair[@targetName("U") T](@targetName("x1") x: T, y: Int)
trait Named { def a: Int }
class Renamed(@targetName("b") val a: Int, val b: Int) extends Named
class Value(@targetName("v1") val a: Int) extends AnyVal { def twice: Int = a * 2 }
trait Scaled(@targetName("f1") val factor: Int)
class Doubled extends Scaled(2)
def minus(@targetName("y") x: Int, y: Int): Int = x - y

@main def targetnameparams(): Unit = {
  val m = new Members(a = 4, b = 1, c = 2)
  m.b = 7
  println(m.sum)
  println(classOf[Members].getDeclaredMethods.map(_.getName).sorted.toList)
  println(Pair(x = "k", 2).copy(x = 5))
  println((Renamed(1, 2): Named).a)
  println(Value(3).twice)
  println(Doubled().factor)
  println(minus(y = 1, x = 4))
}
