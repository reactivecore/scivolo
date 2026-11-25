import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Point(val x: Int, val y: Int) {
  @JSExport def sum: Int = x + y
  @JSExport def scaled(k: Int): Point = new Point(x * k, y * k)
  @JSExport("plus") def add(p: Point, extra: Int = 0): Int = x + p.x + extra
  @JSExport var label: String = "p"
  @JSExport def all(xs: Int*): Int = xs.sum + x
  @JSExport def log(s: String): Unit = println(s"log $s")
  @JSExport def curried(a: Int)(b: Int): Int = a * b
  override def toString = s"Point($x, $y)"
}

class Named {
  @JSExport("total") def sum: Int = 1
  @JSExport("named") def named(): Int = 2
  @JSExport("one") def one(a: Int): Int = a
  @JSExport def two(a: Int = 3): Int = a
  @JSExport("three") val three: Int = 3
}

@JSExportAll
class Settings {
  var level: Int = 1
  def describe(prefix: String): String = s"$prefix$level"
  private def hidden: Int = 0
}

object Registry {
  @JSExport def twice(n: Int): Int = n * 2
  @JSExport def twice(s: String): String = s + s
  @JSExport("twice") def twiceAll(a: Int, b: Int): Int = (a + b) * 2
}

@JSExportTopLevel("Vec")
class Vec(val x: Int, val y: Int) {
  @JSExport def len: Int = x + y
  @JSExportTopLevel("Vec2") def this(x: Int) = this(x, 0)
}

@JSExportTopLevel("Counter")
class Counter(start: Int) extends js.Object {
  var n: Int = start
  def inc(): Int = { n += 1; n }
}

@JSExportTopLevel("Tools")
object Tools {
  @JSExport def hi(s: String): String = "hi " + s
}

object Api {
  @JSExportTopLevel("square") def square(x: Int): Int = x * x
  @JSExportTopLevel("greet") def greet(s: String, punct: String = "!"): String = s + punct
  @JSExportTopLevel("add") def add(a: Int, b: Int): Int = a + b
  @JSExportTopLevel("add") def add(a: String): String = a + "+"
  @JSExportTopLevel("neg") def neg(b: Boolean): Boolean = !b
  @JSExportTopLevel("half") def half(d: Double): Double = d / 2
  @JSExportTopLevel("shout") def shout(s: String): String = s.toUpperCase
  @JSExportTopLevel("nothing") def nothing(): Unit = println("nothing")
  @JSExportTopLevel("join") def join(sep: String, parts: String*): String = parts.mkString(sep)
  @JSExportTopLevel("answer") val answer: Int = 42
  @JSExportTopLevel("count") var count: Int = 0
  @JSExportTopLevel("label") var label: String = "start"
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = new Point(1, 2).asInstanceOf[js.Dynamic]
    println(p.sum)
    println(p.scaled(3))
    val q = new Point(5, 6).asInstanceOf[js.Any]
    println(p.plus(q))
    println(p.plus(q, 10))
    p.label = "q"
    println(p.label)
    println(p.all(1, 2, 3))
    p.log("x")
    println(p.curried(3, 4))
    val n = new Named().asInstanceOf[js.Dynamic]
    println(List(n.total, n.named(), n.one(4), n.two(), n.two(5), n.three).mkString(" "))
    val s = new Settings().asInstanceOf[js.Dynamic]
    s.level = 7
    println(s.describe("level "))
    println(js.typeOf(s.hidden))
    val r = Registry.asInstanceOf[js.Dynamic]
    println(r.twice(4))
    println(r.twice("ab"))
    println(r.twice(1, 2))

    val exports = js.Dynamic.global.process.mainModule.exports
    println(exports.square(5))
    println(exports.greet("a"))
    println(exports.greet("a", "?"))
    println(exports.add(1, 2))
    println(exports.add("x"))
    println(exports.neg(true))
    println(exports.half(3))
    println(exports.shout("hey"))
    println(js.typeOf(exports.nothing()))
    println(exports.join("-", "a", "b", "c"))
    println(exports.answer)
    Api.count += 3
    println(exports.count)
    Api.label = "changed"
    println(exports.label)
    println(Api.answer + Api.count)
    println(exports.Tools.hi("b"))
    val v = js.Dynamic.newInstance(exports.Vec)(1, 2)
    println(v.len)
    println(js.Dynamic.newInstance(exports.Vec)(5).len)
    println(js.typeOf(exports.Vec2))
    val c = js.Dynamic.newInstance(exports.Counter)(10)
    println(c.inc())
  }
}
