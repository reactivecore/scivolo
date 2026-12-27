/** Members of values of a type `K & this.type` in the class `K`. */
trait A { def name: String }
trait Show[X] { def show(x: X): String }
class K(val n: Int):
  opaque type T = Int
  given intShow: Show[T] = new Show[T] { def show(x: T) = "T" + x + " of " + n }
  val v: T = n
  def id(t: T): T = t
  class In(val i: T)
  val p: K & this.type = this
  val q: this.type & K = this
  def a: Int = p.v
  def b: Int = q.v + p.id(q.v)
  def c: Int = p.id(v) + p.n
  def d: String = summon[Show[p.T]].show(p.v)
  def e: Int = p.In(3).i
  def f(x: K & this.type): Int = x.v
  def m(): K & this.type = this
  def g: Int = m().v
trait M { self: A =>
  val p: M & this.type = this
  def x: String = p.name + p.x2
  def x2: String = "x2"
}
object O:
  opaque type S = String
  val s: S = "s"
  val p: O.type & this.type = this
  def len: Int = p.s.length
object Main:
  def main(a: Array[String]): Unit =
    val k = K(5)
    println(List(k.a, k.b, k.c, k.d, k.e, k.f(k), k.g))
    println((new M with A { def name = "m" }).x)
    println(O.len)
