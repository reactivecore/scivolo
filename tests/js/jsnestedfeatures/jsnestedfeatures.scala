import scala.scalajs.js

class Outer(val tag: String) {
  class A(val xs: Int*) extends js.Object {
    def sum(): Int = xs.sum
  }
  class B(val x: Int = 5, val y: String = "y") extends js.Object
  def a(): A = new A(1, 2, 3)
  def b(): B = new B()
  def b2(): B = new B(y = "z")
  def isA(o: Any): Boolean = o.isInstanceOf[A]
  def ctor(): js.Dynamic = js.constructorOf[A]
}

object Main {
  def main(args: Array[String]): Unit = {
    val o = new Outer("t")
    println(o.a().sum())
    println(o.b().x + o.b().y)
    println(o.b2().x + o.b2().y)
    println(o.isA(o.a()))
    println(o.isA(o.b()))
    println(js.typeOf(o.ctor()))
  }
}
