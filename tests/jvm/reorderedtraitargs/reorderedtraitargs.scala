/** Arguments of trait parents evaluated in another order than the parameters'. */
object reorderedtraitargs {
  def p(s: String, n: Int): Int = { print(s + " "); n }
  case class Id(i: Int) extends AnyVal
  class B(val n: Int)
  trait T(val a: Int, val b: Int = p("db", 7), val c: Int = p("dc", 8)) { def show = println(s"$a $b $c") }
  trait Curried(val a: Int)(val b: Int = p("db", 7), val c: Int = p("dc", 8))
  trait Generic[A](val a: A, val l: List[A])
  trait Lambdas(val a: () => Int, val b: Int, val c: () => Int)
  trait Ids(val i: Id, val j: Id)

  class Named extends B(p("n", 1)) with T(c = p("c", 6), a = p("a", 9))
  class Params(k: Int) extends B(1) with T(c = p("c", k), a = p("a", k + 1), b = p("b", 2)) { val q = p("q", k) }
  class Variable(var k: Int) extends B(1) with T(b = { k += 1; k }, a = { k += 1; k })
  class Alone extends T(a = p("a", 9), c = p("c", 6))
  class Clauses extends B(1) with Curried(p("a", 1))(c = p("c", 6))
  trait Extra(val x: Int, val y: Int)
  class TwoTraits(k: Int) extends T(b = p("b", k), a = p("a", k)) with Extra(y = p("y", k), x = p("x", 1))
  class InClass(k: Int) extends B(1) with T(c = { class L { def g = p("c", k) }; new L().g }, a = { def f(i: Int): Int = if i == 0 then k else f(i - 1); f(3) })
  class InLambda(var k: Int) extends B(1) with Lambdas(c = () => { k += 1; k }, b = { k += 1; k }, a = () => k)
  class Text[X](x: X) extends Generic[X](l = List(x, x), a = { print("x "); x })
  class Values(k: Id) extends B(1) with Ids(j = { print("j "); k }, i = Id(p("i", 3)))
  class Outer(o: Int) { class C(k: Int) extends B(1) with T(b = p("b", k + o), a = List(k).map(_ + o).head); object I extends T(b = p("ib", o), a = p("ia", o)) }
  enum E(val n: Int) extends T(b = p("b", n), a = p("a", n + 1)) { case X extends E(1); case Y extends E(5) }
  def anonymous(x: Int) = new T(c = p("c", x), a = p("a", 9)) { val z = 0 }
  def local(x: Int) = { class C(k: Int) extends B(1) with T(c = p("c", x), a = p("a", k)); new C(3) }

  def main(args: Array[String]): Unit = {
    new Named().show; new Params(4).show; new Variable(4).show; new Alone().show; new InClass(4).show; new TwoTraits(4).show
    val c = new Clauses; println(s"${c.a} ${c.b} ${c.c}")
    val l = new InLambda(4); println(s"${l.c()} ${l.b} ${l.a()}")
    val t = new Text("t"); println(s"${t.a} ${t.l}")
    val v = new Values(Id(4)); println(s"${v.i} ${v.j}")
    val o = new Outer(3); new o.C(4).show; o.I.show
    E.Y.show; anonymous(5).show; local(5).show
  }
}
