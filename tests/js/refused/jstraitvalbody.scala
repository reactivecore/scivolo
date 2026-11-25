// refused: 5:6: Members of non-native JS traits must either be abstract, or their right-hand-side must be `js.undefined`.
import scala.scalajs.js

trait T extends js.Object {
  val a: Int = 1
  var b: js.UndefOr[Int] = js.undefined
}
