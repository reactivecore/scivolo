import scala.scalajs.js

class Base extends js.Object {
  val target = js.`new`.target
}

class Derived extends Base

object Newtarget {
  def main(args: Array[String]): Unit = {
    println((new Base).target == js.constructorOf[Base])
    println((new Derived).target == js.constructorOf[Derived])
  }
}
