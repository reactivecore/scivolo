// refused: nativenoglobal.scala:5:6: Native JS classes, vals and defs must have exactly one annotation among @JSGlobal and @JSImport.
import scala.scalajs.js

@js.native
class Nativenoglobal extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(new Nativenoglobal)
}
