//> using scala 3.9.0
// Sealed classes local to inline methods, copied at each call.

object sealedinline {
  transparent inline def nested: Int = {
    sealed trait S
    object P extends S
    object Q extends S
    (Q: S) match {
      case P => 1
      case Q => 2
    }
  }

  inline def plain(n: Int): String = {
    sealed abstract class T
    class A(val i: Int) extends T
    object B extends T
    final class C extends T
    val t: T = if (n > 0) new A(n) else if (n == 0) B else new C
    t match {
      case a: A => "A" + a.i
      case B => "B"
      case _: C => "C"
    }
  }

  def main(args: Array[String]): Unit = {
    println(nested)
    println(nested + nested)
    println(plain(3))
    println(plain(0))
    println(plain(-1))
  }
}
