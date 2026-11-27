class Session {
  def settle(forPage: Boolean = false)(onChanges: Seq[Int] => Unit = _ => ()): Unit = {
    onChanges(Seq(if (forPage) 1 else 0))
  }
  def pick(a: Int, b: Int = 2)(c: Int = a + b): Int = a + b + c
  def q(a: Int, b: Int)(c: Int = a, d: Int = b): Int = a + b + c + d
  def r[T](a: T, b: Int)(c: List[T] = List(a)): List[T] = c :+ a
}

object Main {
  def num(n: Int): Int = n
  def main(args: Array[String]): Unit = {
    val s = Session()
    s.settle(forPage = true)(c => println(s"explicit $c"))
    s.settle(true)()
    s.settle(forPage = true)()
    s.settle(forPage = num(0) == 0)()
    s.pick(b = 3, a = 1)()
    s.pick(a = num(1))()
    s.q(b = num(1), a = num(2))(d = num(3))
    s.q(b = num(1), a = num(2))()
    s.r(b = num(1), a = "x")()
    println("done")
  }
}
