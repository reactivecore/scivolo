import scala.scalajs.js

class Bag(items: List[Int]) extends js.Object {
  private val offset = 10
  lazy val total: Int = items.map(_ + offset).sum
  def scaled(k: Int): List[Int] = items.map(x => x * k + offset)
  def me: Bag = this
  def each(f: js.Function1[Int, Unit]): Unit = items.foreach(x => f(x))
  var log: String = ""
  def add(s: String): this.type = { log += s; this }
}

object Jsclassbodies {
  def main(args: Array[String]): Unit = {
    val b = new Bag(List(1, 2, 3))
    println(b.total)
    println(b.total)
    println(b.scaled(2))
    println(b.me eq b)
    b.each((x: Int) => println("item " + x))
    println(b.add("a").add("b").log)
  }
}
