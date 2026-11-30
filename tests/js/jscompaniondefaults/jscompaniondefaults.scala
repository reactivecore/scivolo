import scala.scalajs.js

class ScalaWithJSCompanion(val foo: Int = -1)
object ScalaWithJSCompanion extends js.Object

object JsCompanionDefaults {
  def main(args: Array[String]): Unit = {
    println(new ScalaWithJSCompanion().foo)
    println(new ScalaWithJSCompanion(5).foo)
  }
}
