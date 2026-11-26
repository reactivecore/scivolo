// refused: 8:15: error overriding method b in class A of type => scala.collection.mutable.ArrayBuffer[scala.util.Try[Int]] called from JS as 'property 'b''
import scala.scalajs.js

abstract class A extends js.Object {
  def b: scala.collection.mutable.ArrayBuffer[scala.util.Try[Int]] = null
}
trait T extends A {
  override def b: scala.collection.mutable.ArrayBuffer[scala.util.Try[Int]] = null
}
