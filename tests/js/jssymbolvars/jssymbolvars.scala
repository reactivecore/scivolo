import scala.scalajs.js
import scala.scalajs.js.annotation._

object JSSymbolVars {
  lazy val sym1 = js.Symbol()

  @js.native
  @JSGlobal("Object")
  class PropVarClass extends js.Object {
    @JSName(sym1)
    var internalVar: Double = js.native
  }

  trait PropVarTrait extends js.Any {
    @JSName(sym1)
    var internalVar: Double
  }

  def main(args: Array[String]): Unit = {
    val obj = new PropVarClass
    obj.internalVar = 0.2
    println(obj.internalVar)
    val t = obj.asInstanceOf[PropVarTrait]
    t.internalVar = 8.5
    println(t.internalVar)
  }
}
