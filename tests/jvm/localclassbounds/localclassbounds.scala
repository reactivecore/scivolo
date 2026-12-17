import scala.reflect.Selectable.reflectiveSelectable

trait Box[+A] { def get: A }
trait Node[N <: Node[N]] { def next: N; def depth: Int }
trait HasV { def v: Any }
class Dyn extends Selectable { def selectDynamic(n: String): Any = "dyn-" + n }

object Test {
  def id[T](t: T): T = t

  def main(args: Array[String]): Unit = {
    println(id { class P[X](val x: X) { override def toString = "P" + x }; new P(5) })
    val p = id { class P[X](x: X) extends Box[X] { def get: X = x; def other = 1 }; new P(5) }
    println(p.get + 1)
    val q = id { case class Q[X](x: X) extends Box[X] { def get: X = x }; Q("s") }
    println(q.get.length)
    val r = id { class C(val k: Int) extends Ordered[C] { def compare(o: C) = k - o.k }; new C(2) }
    println(r.compare(r))
    println(r < r)
    val n = id { class M(d: Int) extends Node[M] { def next = new M(d + 1); def depth = d }; new M(0) }
    println(n.next.next.depth)
    val c = id { case class K(i: Int) extends Ordered[K] { def compare(o: K) = i - o.i }; K(3) }
    println(c <= c)
    println(c)
    val a = id {
      class B extends HasV { def v: Int = 7; override def toString = "B" }
      class A extends scala.reflect.Selectable { def b: B = new B; val w: B = new B }
      new A
    }
    println(a.b.v + a.w.v)
    val d = id {
      class B extends HasV { def v: Int = 7 }
      class A extends Dyn { def b: B = new B }
      new A
    }
    println(d.b)
    val e: Dyn { def b: Object & HasV } = (new Dyn).asInstanceOf[Dyn { def b: Object & HasV }]
    println(id(e).b)
  }
}
