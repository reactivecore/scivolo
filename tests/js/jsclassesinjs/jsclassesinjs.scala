import scala.scalajs.js

class Outer(val tag: String) extends js.Object {
  class Inner(val x: Int) extends js.Object {
    def show(): String = tag + x
  }
  def make(n: Int): Inner = new Inner(n)
}

object Holder extends js.Object {
  class Thing(val v: Int) extends js.Object
  def thing(): Thing = new Thing(3)
}

class NoParams extends js.Object {
  class C extends js.Object {
    val c = 4
  }
  def make(): C = new C
}

object Main {
  def main(args: Array[String]): Unit = {
    val o = new Outer("t")
    println(o.make(3).show())
    println(Holder.thing().v)
    println(new NoParams().make().c)
  }
}
