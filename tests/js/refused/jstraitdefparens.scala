// refused: 5:32: In non-native JS traits, defs with parentheses must be abstract.
import scala.scalajs.js

trait T extends js.Object {
  def f(): js.UndefOr[Int] = js.undefined
}
