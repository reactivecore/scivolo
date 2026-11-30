import scala.scalajs.js

class ScalaWithJSCompanion(val foo: Int = -1)
object ScalaWithJSCompanion extends js.Object

class JSWithJSCompanion(val foo: Int = -1) extends js.Object
object JSWithJSCompanion extends js.Object

class JSWithScalaCompanion(val foo: Int = -1) extends js.Object
object JSWithScalaCompanion

object JsCompanionDefaults {
  def main(args: Array[String]): Unit = {
    println(new ScalaWithJSCompanion().foo)
    println(new ScalaWithJSCompanion(5).foo)
    println(new JSWithJSCompanion().foo)
    println(new JSWithJSCompanion(5).foo)
    println(new JSWithScalaCompanion().foo)
  }
}
