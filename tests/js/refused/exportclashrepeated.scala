// refused: 6:3: Conflicting definitions:
import scala.scalajs.js.annotation.*

class A {
  @JSExport("t") def t1(x: Int): Int = 1
  @JSExport("t") def t2(y: Int): Int = 2
  @JSExport("t") def t3(z: Int): Int = 3
}
