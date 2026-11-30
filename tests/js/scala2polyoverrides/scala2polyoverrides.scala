import scala.scalajs.js
import scala.scalajs.js.|
import js.Thenable

class Now[+A](val value: A) extends js.Object with Thenable[A] {
  def `then`[B](
      onFulfilled: js.Function1[A, B | Thenable[B]],
      onRejected: js.UndefOr[js.Function1[scala.Any, B | Thenable[B]]]): Now[B] =
    new Now(onFulfilled(value).asInstanceOf[B])

  def `then`[B >: A](
      onFulfilled: Unit,
      onRejected: js.UndefOr[js.Function1[scala.Any, B | Thenable[B]]]): Now[B] =
    `then`((x: A) => (x: B | Thenable[B]), onRejected)
}

object Scala2PolyOverrides {
  def main(args: Array[String]): Unit = {
    val n = new Now(20)
    println(n.`then`((x: Int) => (x + 1: Int | Thenable[Int]), js.undefined).value)
    println(n.`then`((), js.undefined).value)
  }
}
