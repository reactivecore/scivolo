import scala.scalajs.js

class Base extends js.Object {
  val inherited: Int = 1
  lazy val lz: Int = 2
  def prop: Int = 3
}

class A extends Base {
  def inherited(x: String): String = x // error
  def lz(x: Int): Int = x // error
  def prop(x: Int): Int = x // error
}

class B extends Base {
  def inherited(x: String): String = x
  def inherited(x: Int): Int = x // error
}
