// refused: 13:17: error overriding method b in class A of type => scala.scalajs.js.UndefOr[scalajs.user.Box] called from JS as 'property 'b''
package scalajs.user {
  class Box
}

package p {
  import scala.scalajs.js

  abstract class A extends js.Object {
    def b: js.UndefOr[scalajs.user.Box] = js.undefined
  }
  trait T extends A {
    override def b: js.UndefOr[scalajs.user.Box] = js.undefined
  }
}
