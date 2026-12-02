trait Show[T] { def show(t: T): String }
class A(implicit protected[this] val ev: Show[Int]) {
  def f(o: A): String = { import o.*; implicitly[Show[Int]].show(1) }
}
object Test {
  def main(args: Array[String]): Unit =
    println(new A()(using i => s"a$i").f(new A()(using i => s"b$i")))
}
