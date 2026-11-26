import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
@JSImport("path", JSImport.Namespace, "fallbacks.path")
object Path extends js.Object {
  def join(a: String, b: String): String = js.native
}

@js.native
@JSImport("path", "basename", "fallbacks.basename")
def basename(p: String): String = js.native

@js.native
@JSImport("events", "EventEmitter", "fallbacks.Emitter")
class Emitter() extends js.Object {
  def listenerCount(name: String): Int = js.native
}

object Jsimportfallback {
  def main(args: Array[String]): Unit = {
    println(Path.join("a", "b"))
    println(basename("/x/y.txt"))
    println(new Emitter().listenerCount("e"))
  }
}
