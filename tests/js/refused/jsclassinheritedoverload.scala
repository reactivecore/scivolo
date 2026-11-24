// refused: an overload of a method of a JS super class on Scala.js
import scala.scalajs.js

class Base extends js.Object {
  def show(x: Int): String = "int " + x
}

class Derived extends Base {
  def show(x: String): String = "string " + x
}

object Main {
  def main(args: Array[String]): Unit = println(new Derived().show("a"))
}
