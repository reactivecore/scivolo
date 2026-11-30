import scala.scalajs.js

object Top extends js.Object {
  object InnerScalaObject {
    override def toString(): String = "the InnerScalaObject"
  }

  object InnerJSObject extends js.Object {
    override def toString(): String = "the InnerJSObject"
  }

  class InnerScalaClass(val x: Int)

  class InnerJSClass(val x: Int) extends js.Object {
    override def toString(): String = s"InnerJSClass($x)"
  }
}

object TopJSObject {
  def main(args: Array[String]): Unit = {
    val container = Top.asInstanceOf[js.Dynamic]
    println(js.typeOf(container.InnerScalaObject))
    println(container.InnerScalaObject.toString())
    println(js.typeOf(container.InnerJSObject))
    println(container.InnerJSObject.toString())
    println(js.isUndefined(container.InnerScalaClass))
    println(new Top.InnerScalaClass(543).x)
    val cls = container.InnerJSClass
    println(js.typeOf(cls))
    println(js.Dynamic.newInstance(cls)(5).toString())
  }
}
