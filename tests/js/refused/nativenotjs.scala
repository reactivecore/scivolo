// refused: 5:0: Classes, traits and objects not extending js.Any may not have an @js.native annotation
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal
class Nativenotjs

object Main {
  def main(args: Array[String]): Unit = println(new Nativenotjs)
}
