import scala.annotation.StaticAnnotation
import scala.annotation.unchecked.uncheckedVariance as uV

class tag extends StaticAnnotation
class ann(val n: Int) extends StaticAnnotation

trait Getters { def f: Int @tag = 1; def g: Int @tag = 2; def h(b: Boolean) = if b then f else g }
class Maps[+A](val m: Map[A @uV, A @uV])
class Box[A](val v: (A, Int @ann(1)))
case class Ends(x: Int @ann(1), y: Int @ann(2))

object Patterns {
  def f(): (List[Int], String) = (List(1), "x")
  val (a: List[Int @ann(1)], b: String) = f()
  val h = (a, b)
}

object Inlined {
  inline def pair[T](x: T): (T, T) = {
    val (a: T @ann(1), b: T @ann(2)) = (x, x)
    (a, b)
  }
  val p = pair(1)
}

object Parts {
  type P = (Int @ann(3), String @ann(4))
  val p: P = (1, "r")
  val (i, j) = p
  val Ends(x, y) = Ends(1, 2)
  def box: Box[Int @ann(2)] = Box((1, 2))
  val v = box.v
  val max = (a: Int @ann(5), b: Int @ann(6)) => if a > b then a else b
  def list(x: Int @ann(5), y: Int @ann(6)) = List(x, y)
  def get(o: Option[Int @ann(7)]) = o match {
    case Some(v) => v
    case None => (0: @ann(8))
  }
}

object Test {
  def main(args: Array[String]): Unit = {
    println(Patterns.h)
    println(Inlined.p)
    println((Parts.i, Parts.j, Parts.x, Parts.y, Parts.v))
    println((Parts.max(1, 2), Parts.list(1, 2), Parts.get(Some(3)), Parts.get(None)))
    println((new Getters {}.h(false), Maps(Map(1 -> 1)).m))
  }
}
