import scala.scalajs.js

trait A
trait B
class AB extends A with B
class Base
class Sub extends Base

class Chooser extends js.Object {
  def f(x: A): String = "f A"
  def f(x: B): String = "f B"
  def g(x: B): String = "g B"
  def g(x: A): String = "g A"
  def k(x: Byte): String = "k byte"
  def k(x: Int): String = "k int"
  def k(x: Double): String = "k double"
  def k(x: String): String = "k string"
  def k(x: Base): String = "k base"
  def k(x: Sub): String = "k sub"
  def m(x: Int, y: String = "d"): String = "m int " + y
  def m(x: String, y: Int): String = "m string " + y
  def m(x: Unit): String = "m unit"
}

object Jsclassoverloadtraits {
  def main(args: Array[String]): Unit = {
    val c = new Chooser
    val ab: A = new AB
    println(c.f(ab))
    println(c.g(ab))
    val d = c.asInstanceOf[js.Dynamic]
    println(d.k(1))
    println(d.k(300))
    println(d.k(1.5))
    println(d.k("s"))
    println(d.k(new Sub().asInstanceOf[js.Any]))
    println(d.k(new Base().asInstanceOf[js.Any]))
    try println(d.k(null))
    catch { case e: js.JavaScriptException => println("k null: no overload") }
    println(d.m(1))
    println(d.m(1, js.undefined))
    println(d.m("x", 2))
    println(d.m(js.undefined))
  }
}
