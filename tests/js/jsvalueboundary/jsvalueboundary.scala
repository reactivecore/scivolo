import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Meter(val v: Double) extends AnyVal {
  override def toString: String = s"Meter($v)"
}

class Name(val s: String) extends AnyVal

class Api extends js.Object {
  def twice(m: Meter): Meter = new Meter(m.v * 2)
  def twice(n: Name): Name = new Name(n.s * 2)
  def many(ms: Meter*): Double = ms.map(_.v).sum
  def opt(m: Meter = new Meter(7)): Double = m.v
  def gen[T](t: T): T = t
  var cur: Meter = new Meter(0)
  def arr(): js.Array[Meter] = js.Array(new Meter(1), new Meter(2))
}

class Exp {
  @JSExport def scaled(m: Meter, k: Int): Meter = new Meter(m.v * k)
  @JSExport def name: Name = new Name("n")
}

object Main {
  def main(args: Array[String]): Unit = {
    val a = new Api
    println(a.twice(new Meter(2)).v)
    println(a.twice(new Name("ab")).s)
    println(a.many(new Meter(1), new Meter(2)))
    println(a.opt())
    println(a.opt(new Meter(3)))
    println(a.gen(new Meter(4)).v)
    a.cur = new Meter(5)
    println(a.cur.v)
    println(a.arr().map(_.v).sum)
    val d = a.asInstanceOf[js.Dynamic]
    println(d.twice(new Meter(6).asInstanceOf[js.Any]))
    println(d.many(new Meter(1).asInstanceOf[js.Any], new Meter(2).asInstanceOf[js.Any]))
    println(js.typeOf(d.cur))
    println(d.cur)
    val e = (new Exp).asInstanceOf[js.Dynamic]
    println(e.scaled(new Meter(2).asInstanceOf[js.Any], 3))
    println(e.name)
    println(js.typeOf(e.name))
    val f: js.Function1[Meter, Double] = (m: Meter) => m.v + 1
    println(f(new Meter(1)))
    val g = f.asInstanceOf[js.Dynamic]
    println(g(new Meter(2).asInstanceOf[js.Any]))
  }
}
