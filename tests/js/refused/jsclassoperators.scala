// refused: 7:6: A non-native JS class cannot declare a method named like a binary operation without `@JSName`
import scala.scalajs.js
import scala.scalajs.js.annotation.JSBracketAccess

class Vec(val x: Int) extends js.Object {
  def apply(i: Int): Int = x
  def +(that: Vec): Vec = new Vec(x + that.x)
  def unary_- : Vec = new Vec(-x)
  @JSBracketAccess def at(i: Int): Int = x
}

object Main {
  def main(args: Array[String]): Unit = println(new Vec(1))
}
