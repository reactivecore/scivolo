trait U[X <: AnyKind] { type Y <: X }
class C extends U[List] { type Y = List; def len(xs: Y[Int]): Int = xs.length }

object anykindbound {
  def h(u: U[List])(xs: u.Y[Int]): Int = xs.length
  def m(u: U[Map])(xs: u.Y[Int, String]): Option[String] = xs.get(1)

  def main(args: Array[String]): Unit = {
    println(h(new U[List] { type Y = List })(List(1, 2)))
    println(m(new U[Map] { type Y = Map })(Map(1 -> "a")))
    println(new C().len(List(1, 2, 3)))
  }
}
