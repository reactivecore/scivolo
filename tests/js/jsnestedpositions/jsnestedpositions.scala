import scala.scalajs.js

class Outer(
    val tag: String,
    val n: Int
) extends Object
    with Serializable {
  val first = 1

  class A(val x: Int = 1, val y: String = "y")
      extends js.Object {
    def s: String = y + x
  }

  def isA(o: Any): Boolean =
    o
      .isInstanceOf[A]
  def isA2(o: Any): Boolean = (o).isInstanceOf[A]
  def mk(): A = new A(
    y = "z",
    x = 3
  )
}

class Meter(val v: Double) extends AnyVal

class Many extends js.Object {
  def one(
      x: Meter,
      y: Int = 2
  ): Meter =
    new Meter(
      x.v * y
    )
  val unit: Meter =
    new Meter(1)
}

object Main {
  def main(args: Array[String]): Unit = {
    val o = new Outer("t", 1)
    val a = o.mk()
    println(a.s)
    println(o.isA(a))
    println((o).isA2(new (o.A)()))
    val p = (new Outer("u", 2))
    println(p.isA(a))
    println(p.isA2(new p.A(y = "q")))
    val m = new Many
    println(m.one(y = 3, x = new Meter(2)).v)
    println((m).one(new Meter(4)).v)
    def local(k: Int) = {
      class L(
          val z: Int
      ) extends js.Object {
        def get = z + k
      }
      (new L(
        k)).get
    }
    println(local(5))
  }
}
