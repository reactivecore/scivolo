// refused: Only a static object whose companion class is a non-native JS class may export its members as static.
import scala.scalajs.js.annotation.*

object NoCompanion {
  @JSExportStatic def f(): Int = 1
}
