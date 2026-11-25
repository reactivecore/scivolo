// refused: 4:8: A non-native JS trait cannot have constructor parameters
import scala.scalajs.js

trait T(x: Int) extends js.Object
