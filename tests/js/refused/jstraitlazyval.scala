// refused: 5:11: A non-native JS trait cannot contain lazy vals
import scala.scalajs.js

trait T extends js.Object {
  lazy val a: js.UndefOr[Int] = js.undefined
}
