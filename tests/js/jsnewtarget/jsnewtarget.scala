import scala.scalajs.js

class Base extends js.Object {
  val target: js.Dynamic = js.`new`.target
  var seen: js.Any = ()
  seen = js.`new`.target
}

class Derived extends Base

object Jsnewtarget {
  def main(args: Array[String]): Unit = {
    val b = new Base
    println(b.target == js.constructorOf[Base])
    println(b.seen == js.constructorOf[Base])
    val d = new Derived
    println(d.target == js.constructorOf[Derived])
    println(d.target == js.constructorOf[Base])
  }
}
