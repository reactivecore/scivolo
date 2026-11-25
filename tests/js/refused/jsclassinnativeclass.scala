// refused: 8:8: Native JS classes and traits cannot contain non-native JS classes, traits or objects
import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
@JSGlobal
class N extends js.Object {
  class Inner extends js.Object
}
