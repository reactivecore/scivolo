import scala.scalajs.js

class Base[T] extends js.Object {
  lazy val a: Any = 1
  def b: Any = 2
  def f(x: T): String = "base"
}

class Sub extends Base[String] {
  override lazy val a: Int = 10
  override lazy val b: Int = 20
  override def f(x: String): String = "sub " + x
  def f(x: Int): String = "int " + x
}

object JsClassCovariantOverrides {
  def main(args: Array[String]): Unit = {
    val s = new Sub
    println(s.a + s.b)
    println(s.f("x") + " " + s.f(1))
    val d = s.asInstanceOf[js.Dynamic]
    println(d.a.toString + " " + d.f("y") + " " + d.f(2))
  }
}
