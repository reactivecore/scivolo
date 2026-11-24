import scala.scalajs.js
import scala.scalajs.js.annotation._

@js.native
@JSImport("path", JSImport.Namespace)
object Path extends js.Object {
  def join(a: String, b: String): String = js.native
  val sep: String = js.native

  @js.native
  object posix extends js.Object {
    def dirname(p: String): String = js.native
  }
}

@js.native
@JSImport("path", "posix")
object Posix extends js.Object {
  def basename(p: String): String = js.native
}

@js.native
@JSImport("path", JSImport.Default)
object PathDefault extends js.Object {
  def extname(p: String): String = js.native
}

@js.native
@JSImport("events", "EventEmitter")
class Emitter() extends js.Object {
  def listenerCount(name: String): Int = js.native
}

@js.native
@JSImport("events", JSImport.Default)
class DefaultEmitter() extends js.Object {
  def eventNames(): js.Array[String] = js.native
}

@js.native
@JSImport("path", "delimiter", "globalThis.pathDelimiter")
object Delimiter extends js.Object

@js.native
@JSImport("util")
object types extends js.Object {
  def isDate(x: js.Any): Boolean = js.native
}

object Jsimports {
  @js.native
  @JSImport("path", "dirname")
  def dirname(p: String): String = js.native

  @js.native
  @JSImport("path")
  def basename(p: String): String = js.native

  @js.native
  @JSImport("path", "sep")
  val separator: String = js.native

  def main(args: Array[String]): Unit = {
    println(Path.join("a", "b"))
    println(Path.sep)
    println(Posix.basename("/x/y.txt"))
    println(PathDefault.extname("y.txt"))
    println(new Emitter().listenerCount("e"))
    println(new DefaultEmitter().eventNames().length)
    println(js.typeOf(Delimiter))
    println(types.isDate(new js.Date(0)))
    println(dirname("/x/y.txt"))
    println(basename("/x/y.txt"))
    println(separator)
    println(Path.posix.dirname("/a/b"))
  }
}
