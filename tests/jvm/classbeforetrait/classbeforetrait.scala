/** Classes before the parameterized traits they extend. */
object classbeforetrait {
  class C extends U(1)
  class D(n: Int) extends B(n) with U(n + 1) with G[String]("g", List("h"))
  object O extends G[Int](1, Nil)
  class E[X](x: X) extends G[X](x, List(x)) with V(1, 2)
  class Inferred extends Function((x: Int) => x + 1)
  def anonymous = new U(5) {}
  def local = { class L extends U(6); new L }
  trait U(val x: Int)
  trait G[A](val a: A, val l: List[A])
  trait V(val vs: Int*)
  trait Function[Y](val f: Int => Y)
  class Reversed extends Function((x: Int) => List(x))
  class B(val n: Int)

  def main(args: Array[String]): Unit = {
    val d = new D(3)
    println(s"${(new C).x} ${d.n} ${d.x} ${d.a} ${d.l} ${O.a}")
    val e = new E("e"); println(s"${e.l} ${e.vs} ${anonymous.x} ${local.x} ${new Last().x}")
    println(s"${new Inferred().f(1)} ${new Reversed().f(2)}")
  }
}

class Last extends Later(7)
trait Later(val x: Int)
