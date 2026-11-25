// refused: 8:8: Native JS objects cannot contain inner non-native JS classes or objects
import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
@JSGlobal
object N extends js.Object {
  class Inner extends js.Object
}
