import scala.scalajs.js
import scala.scalajs.js.annotation.JSName

class Temp(private var celsius: Double) extends js.Object {
  private val scale = 1.8
  def fahrenheit: Double = celsius * scale + 32
  def fahrenheit_=(f: Double): Unit = celsius = (f - 32) / scale
  @JSName("reset") def clear(): Unit = celsius = 0
  def describe(prefix: String = "T", suffix: String = "!"): String = prefix + ":" + celsius + suffix
  def sum(xs: Int*): Int = xs.sum
  def first(x: Int, rest: String*): String = x.toString + rest.mkString(",")
  private def twice(x: Double): Double = x * 2
  def doubled: Double = twice(celsius)
}

class Greeter(val name: String = "world", times: Int = 1) extends js.Object {
  def greet(): String = ("hello " + name) * times
}

object Registry extends js.Object {
  var count: Int = 0
  def register(): Int = { count += 1; count }
}

object Jsclassmembers {
  def main(args: Array[String]): Unit = {
    val t = new Temp(100)
    println(t.fahrenheit)
    t.fahrenheit = 32
    println(t.fahrenheit)
    t.clear()
    println(t.describe())
    println(t.describe("X"))
    println(t.describe("X", "?"))
    println(t.sum(1, 2, 3))
    println(t.sum())
    println(t.first(1, "a", "b"))
    println(t.doubled)
    println(new Greeter().greet())
    println(new Greeter("you", 2).greet())
    println(Registry.register())
    println(Registry.register())
    println(Registry.count)
    val dyn = t.asInstanceOf[js.Dynamic]
    println(dyn.fahrenheit)
    dyn.reset()
    println(dyn.describe("D"))
    println(js.constructorOf[Greeter] != null)
    val g = js.Dynamic.newInstance(js.constructorOf[Greeter])("js", 3).asInstanceOf[Greeter]
    println(g.greet())
  }
}
