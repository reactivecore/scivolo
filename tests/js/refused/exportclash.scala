// refused: 5:3: Conflicting definitions:
import scala.scalajs.js.annotation.*

class A {
  @JSExport("x") def a: Int = 1
  @JSExport("x") def b: Int = 2
  @JSExport("y") def c: Int = 1
  @JSExport("y") def d(i: Int): Int = 2
  var e: Int = 1
  @JSExport("e") def f: Int = e
  @JSExport("e") def g(v: Int): Unit = e = v
  @JSExport("m") def m1(i: Int, s: String): Int = i
  @JSExport("m") def m2(j: Int, t: String): String = t
}

object O {
  @JSExport("n") def n1(a: Array[Int]): Int = 1
  @JSExport("n") def n2(b: Array[Int]): Int = 2
}
