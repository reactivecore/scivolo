import scala.scalajs.js
import scala.scalajs.js.annotation._

class ClassContainer(xxx: String) {
  class Inner(withDefault: String = "inner")(dependentDefault: String = withDefault) extends js.Object {
    def this(x: Int) = this(x.toString)()
    def foo(m: String = "foo"): String = s"$xxx $withDefault $dependentDefault $m"
  }
  object Inner

  class PrivateCompanion(withDefault: String = "inner") extends js.Object {
    def foo(m: String = "foo"): String = s"$xxx $withDefault $m"
  }
  private object PrivateCompanion
}

trait TraitContainer {
  def xxx: String
  class Inner(withDefault: String = "inner")(dependentDefault: String = withDefault) extends js.Object {
    def this(x: Int) = this(x.toString)()
    def foo(m: String = "foo"): String = s"$xxx $withDefault $dependentDefault $m"
  }
  object Inner
}

class TraitSub(val xxx: String) extends TraitContainer

class JSContainer(xxx: String) extends js.Object {
  class Inner(withDefault: String = "inner")(dependentDefault: String = withDefault) extends js.Object {
    def this(x: Int) = this(x.toString)()
    def foo(m: String = "foo"): String = s"$xxx $withDefault $dependentDefault $m"
  }
  @JSName("InnerOtherName")
  object Inner
}

object Jsinnerdefaults {
  def main(args: Array[String]): Unit = {
    val c = new ClassContainer("c")
    println(js.Dynamic.newInstance(js.constructorOf[c.Inner])().foo())
    println(js.Dynamic.newInstance(js.constructorOf[c.Inner])("x", js.undefined).foo("y"))
    println(js.Dynamic.newInstance(js.constructorOf[c.PrivateCompanion])().foo())
    val t = new TraitSub("t")
    println(js.Dynamic.newInstance(js.constructorOf[t.Inner])().foo())
    val j = new JSContainer("j")
    println(js.Dynamic.newInstance(js.constructorOf[j.Inner])().foo())
    println(js.Dynamic.newInstance(js.constructorOf[j.Inner])(5).foo())
  }
}
