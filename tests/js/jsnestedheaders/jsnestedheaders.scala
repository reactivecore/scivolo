import scala.scalajs.js

class Box[T](
    val t: T
) {
  def describe(
      k: Int
  ): String = {
    val s = t.toString
    s * k
  }

  class In(
      val a: Int = 1,
      val b: String = "b"
  ) extends js.Object {
    def both: String = b + a + t
  }

  object Obj extends js.Object {
    val name = "obj"
  }

  def test(x: Any): Boolean = ((x: Any)).isInstanceOf[In]
  def make(): In =
    new In(
      b = describe(2),
      a = describe(1).length
    )
}

class Plain {
  class Q extends js.Object
  def q(): Any = new Q
}

class Host extends js.Object {
  class Nested(val z: Int) extends js.Object
  def mk(z: Int): Nested = new Nested(z)
  def is(o: Any): Boolean = o.isInstanceOf[Nested]
}

object Main {
  def main(args: Array[String]): Unit = {
    val b = new Box("x")
    println(b.make().both)
    println(b.test(b.make()))
    println(b.Obj.name)
    println(new Plain().q() != null)
    val h = new Host
    println(h.mk(3).z)
    println(h.is(h.mk(1)))
    def local[U](u: U): Any = {
      class L extends js.Object {
        def get: U = u
      }
      val l = new L
      if ((l: Any).isInstanceOf[L]) l.get
      else "no"
    }
    println(local(7))
  }
}
