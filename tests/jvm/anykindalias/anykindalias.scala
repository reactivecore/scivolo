trait T[X <: AnyKind] { type Y = X }
class C extends T[List] { def x: Y[Int] = List(3) }

object anykindalias {
  def f(t: T[List]): t.Y[Int] = List(1)
  def g(t: T[Map]): t.Y[Int, String] = Map(1 -> "a")
  def h(t: T[List])(xs: t.Y[Int]): Int = xs.length

  def main(args: Array[String]): Unit = {
    println(f(new T[List] {}))
    println(g(new T[Map] {}))
    println(h(new T[List] {})(List(1, 2)))
    println(new C().x)
  }
}
