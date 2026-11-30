import scala.scalajs.js

class Parent extends js.Object {
  var x: Int = 43
  def bar: Int = x
  def baz_=(v: Int): Unit = x = v * 2
}

class Child extends Parent {
  def bar_=(v: Int): Unit = x = v
  def baz: Int = x + 1
}

object Jsinheritedproperties {
  def main(args: Array[String]): Unit = {
    val c = new Child
    println(c.bar)
    c.bar = 7
    println(c.bar)
    val dyn = c.asInstanceOf[js.Dynamic]
    dyn.bar = 9
    println(dyn.bar)
    dyn.baz = 3
    println(dyn.baz)
    println(c.x)
  }
}
