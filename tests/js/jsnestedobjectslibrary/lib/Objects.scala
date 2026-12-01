package objlib

import scala.scalajs.js

class JsOuter(val x: Int) extends js.Object {
  object Obj extends js.Object {
    val o = "obj"
    def plus(y: Int): Int = x + y
  }
}

class ScalaOuter(val x: Int) {
  object Obj extends js.Object {
    val o = "scala obj"
    def times(y: Int): Int = x * y
  }
}

trait WithObj {
  object TraitObj extends js.Object {
    val t = "trait obj"
  }
}
