/** Paths of a library through a value that both sides of an intersection have, one as a singleton, and
  * members of its opaque types that override abstract ones.
  */
import lib.*

object Test {
  def main(args: Array[String]): Unit = {
    println(show(d1(both)) + ", " + show(d2(both)))
    println(show(d1(method)) + ", " + show(d2(method)))
    val b = new Bounded[A & Q](both)
    println(b.s + ", " + show(d1(b.x)) + ", " + show(d2(b.x)) + ", " + show((new SelfM).s))
    val m = new MidC
    println(Bound.same(Bound.v) + 1 + m.same(m.v))
  }
}
