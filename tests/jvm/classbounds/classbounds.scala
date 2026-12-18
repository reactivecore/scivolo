trait Named { def name: Any }
trait Self { def me: Any }

object Test {
  def id[T](b: T): T = b

  def main(args: Array[String]): Unit = {
    println(id { case class Q(s: String); Q("z") })
    println(id { case class P(s: String)(val i: Int) { def copied = copy("b")(i) }; P("a")(1).copied })
    val n = id { class Dog extends Named { def name: String = "rex"; def bark = 1 }; new Dog }.name
    println(n.length)
    val m = id { class C extends Self { def me: C = this; override def toString = "C" }; new C }
    println(m.me.me)
    val l = List(1, 2).map(i => { case class R(i: Int); R(i) })
    println(l)
  }
}
