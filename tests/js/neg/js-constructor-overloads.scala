import scala.scalajs.js

trait A extends js.Object
trait B extends js.Object

class Ctors(val x: Int) extends js.Object {
  def this(a: A) = this(1)
  def this(b: B) = this(2) // error
}
