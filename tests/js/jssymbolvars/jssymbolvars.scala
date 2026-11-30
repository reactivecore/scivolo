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

  trait InnerObjectTrait extends js.Any {
    @JSName(sym1)
    val innerObject: AnyRef
  }

  class WithInnerObject extends js.Object with InnerObjectTrait {
    @JSName(sym1)
    object innerObject {
      override def toString(): String = "WithInnerObject.innerObject"
    }
  }

  def main(args: Array[String]): Unit = {
    val withInner = new WithInnerObject
    println(js.typeOf(withInner.innerObject.asInstanceOf[js.Any]))
    println(withInner.innerObject.toString())
    val asTrait: InnerObjectTrait = withInner
    println(asTrait.innerObject.toString())

    val obj = new PropVarClass
    obj.internalVar = 0.2
    println(obj.internalVar)
    val t = obj.asInstanceOf[PropVarTrait]
    t.internalVar = 8.5
    println(t.internalVar)
  }
}
