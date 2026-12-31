trait Lifted[F[_]] {
  type V[X] <: F[X]
  opaque type U[X] <: F[X] = F[X]
  def lift[X](a: F[X]): U[X] = a
}
object options extends Lifted[Option] { type V[X] = Some[X] }

trait Rows {
  type R <: (a: Int, b: String)
  type Applied[X] <: (a: X, b: String)
  def r: R
  def applied: Applied[Int]
  def first: Int = r.apply(0) + r.size + r.a
  def names: List[String] = List(r, r).map((a, b) => b + a)
  def appliedNames: List[String] = List(applied).map((a, b) => b + a)
}

object Boxes {
  opaque type Box[A] = List[A]
  def box: Box[Int] = List(7)
  extension [A](x: Box[A]) def content: A = x.head
}
trait Boxed { type B <: Boxes.Box[Int]; def b: B; def content = b.content }

object boundedmembers {
  def option(x: options.U[Int]): Option[Int] = x
  def first(h: Lifted[List])(x: h.U[Int], y: h.V[Int]) = x.head + y.map(_ + 1).sum

  def main(args: Array[String]): Unit = {
    println(option(options.lift(Some(1))))
    println(options.lift(Some(1)).get)
    val lists = new Lifted[List] { type V[X] = List[X] }
    println(first(lists)(lists.lift(List(1, 2)), List(3)))

    val rows = new Rows {
      type R = (a: Int, b: String)
      type Applied[X] = (a: X, b: String)
      def r = (a = 3, b = "c")
      def applied = (a = 4, b = "d")
    }
    println(rows.first)
    println(rows.names)
    println(rows.appliedNames)
    println(new Boxed { type B = Boxes.Box[Int]; def b = Boxes.box }.content)
  }
}
