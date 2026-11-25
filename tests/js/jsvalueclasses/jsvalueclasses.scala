import scala.scalajs.js

class Meter(val v: Double) extends AnyVal {
  def show: String = s"${v}m"
}

class Many extends js.Object {
  def m(x: Meter): String = "meter " + x.show
  def m(s: String): String = "s " + s
  def arr(a: Array[String]): String = "strings " + a.length
  def arr(a: Array[Object]): String = "objects " + a.length
  def arr(a: Array[Int]): String = "ints " + a.length
  def seq(l: List[Int]): String = "list " + l.size
  def seq(s: Seq[Int]): String = "seq " + s.size
  def sum(xs: Int*): Int = xs.sum
  def sum(s: String): String = s
  def one(x: Meter): Meter = new Meter(x.v * 2)
  val unit: Meter = new Meter(1)
}

class Box[T](val v: T) extends js.Object {
  def put(x: T): String = "T " + x
  def put(x: Int, y: Int): String = "ii " + (x + y)
}

object Main {
  def main(args: Array[String]): Unit = {
    val m = new Many().asInstanceOf[js.Dynamic]
    println(m.m(new Meter(3).asInstanceOf[js.Any]))
    println(m.m("x"))
    println(m.arr(Array("a").asInstanceOf[js.Any]))
    println(m.arr(Array[Object]("a", "b").asInstanceOf[js.Any]))
    println(m.arr(Array(1, 2, 3).asInstanceOf[js.Any]))
    println(m.seq(List(1).asInstanceOf[js.Any]))
    println(m.seq(Vector(1, 2).asInstanceOf[js.Any]))
    println(m.sum(1, 2, 3))
    println(m.sum("s"))
    val r = m.one(new Meter(2).asInstanceOf[js.Any]).asInstanceOf[Meter]
    println(r.show)
    println(m.unit)
    val n = new Many
    println(n.one(new Meter(5)).show)
    val b = new Box[String]("x").asInstanceOf[js.Dynamic]
    println(b.put("y"))
    println(b.put(1, 2))
  }
}
