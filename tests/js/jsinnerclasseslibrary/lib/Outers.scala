package innerlib

import scala.scalajs.js

class Outer(val x: Int) extends js.Object {
  class Inner(val z: Int) extends js.Object {
    def sum(): Int = x + z
  }
}

class ScalaOuter(val x: Int) {
  class Inner(val z: Int) extends js.Object {
    def sum(): Int = x * z
  }
}

class SubOuter(n: Int) extends Outer(n)
