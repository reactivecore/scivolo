// refused: have the same type (x: Object, l: List): Object after erasure.
import scala.scalajs.js.annotation.*

class A {
  @JSExport("g") def g1[T](x: T, l: List[Int]): Int = 1
  @JSExport("g") def g2(y: Any, m: List[String]): Int = 2
}
