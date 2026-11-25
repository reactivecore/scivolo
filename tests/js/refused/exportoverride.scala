// refused: 9:2: error overriding method $js$exported$meth$m in class A of type (x: Int): Any;
import scala.scalajs.js.annotation.*

class A {
  @JSExport def m(x: Int): Int = x
}

class B extends A {
  @JSExport override def m(x: Int): Int = 2
  @JSExport def m(x: String): Int = 3
  @JSExport("other") def n: Int = 4
}
