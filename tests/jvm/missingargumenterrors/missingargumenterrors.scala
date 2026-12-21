import scala.compiletime.testing.typeCheckErrors

final class Vec[+A] private (val v: Vector[A])
object Vec {
  def apply[A](head: A, tail: Vector[A]): Vec[A] = new Vec(head +: tail)
}

object Missingargumenterrors {
  def plain(a: Int, b: String, c: Boolean = true): Int = a
  def curried(a: Int)(b: String, c: Int): Int = a

  def main(args: Array[String]): Unit = {
    typeCheckErrors("val bad: Vec[Int] = Vec(Vector(1))").foreach(e => println(e.message))
    typeCheckErrors("plain(1)").foreach(e => println(e.message))
    typeCheckErrors("curried(1)(\"b\")").foreach(e => println(e.message))
    println(typeCheckErrors("plain(1, \"b\")").size)
  }
}
