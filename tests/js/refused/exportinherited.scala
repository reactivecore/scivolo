// refused: a JS export also inherited from a base class or trait on Scala.js
import scala.scalajs.js.annotation.*

class A {
  @JSExport def f(x: Int): Int = x
}

class B extends A {
  @JSExport def f(x: String): String = x
}
