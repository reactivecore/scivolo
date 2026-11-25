import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Fmt extends js.Object {
  def toString(radix: Int): String = "radix " + radix
}

class Num(val n: Int) {
  @JSExport("toString") def show(radix: Int): String = Integer.toString(n, radix)
  override def toString(): String = "Num(" + n + ")"
}

object Main {
  def main(args: Array[String]): Unit = {
    val f = new Fmt()
    println(f.toString(2))
    println(f.asInstanceOf[js.Dynamic].applyDynamic("toString")(16))
    println(f.asInstanceOf[js.Dynamic].applyDynamic("toString")())
    val n = new Num(10).asInstanceOf[js.Dynamic]
    println(n.applyDynamic("toString")(2))
    println(n.applyDynamic("toString")())
  }
}
