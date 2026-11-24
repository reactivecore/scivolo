// refused: 11:55: Constructorofobject.type is not a class type
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("Math")
object Constructorofobject extends js.Object

object Main {
  def main(args: Array[String]): Unit =
    println(js.constructorTag[Constructorofobject.type].constructor)
}
