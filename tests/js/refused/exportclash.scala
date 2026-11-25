// refused: double definition of exporters at tests/js/refused/exportclash.scala:6:3
import scala.scalajs.js.annotation.*

class A {
  @JSExport("x") def a: Int = 1
  @JSExport("x") def b: Int = 2
  @JSExport("y") def c: Int = 1
  @JSExport("y") def d(i: Int): Int = 2
  var e: Int = 1
  @JSExport("e") def f: Int = e
  @JSExport("e") def g(v: Int): Unit = e = v
}
