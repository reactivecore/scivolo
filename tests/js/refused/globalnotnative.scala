// refused: 4:0: @JSGlobal can only be used on native JS definitions (with @js.native).
import scala.scalajs.js.annotation.JSGlobal

@JSGlobal
class Globalnotnative

object Main {
  def main(args: Array[String]): Unit = println(new Globalnotnative)
}
