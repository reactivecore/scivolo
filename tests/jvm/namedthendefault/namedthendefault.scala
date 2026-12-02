class Session {
  def settle(forPage: Boolean = false)(onChanges: Seq[Int] => Unit = c => println(s"default $c")): Unit =
    onChanges(Seq(if (forPage) 1 else 0))
  def q(a: Int, b: Int)(c: Int = a, d: Int = b): Int = a * 1000 + b * 100 + c * 10 + d
  def r[T](a: T, b: Int)(c: List[T] = List(a)): List[T] = c :+ a
}

def num(n: Int): Int = { println(s"num $n"); n }

@main def namedthendefault =
  val s = Session()
  s.settle(forPage = true)(c => println(s"explicit $c"))
  s.settle(true)()
  s.settle(forPage = true)()
  s.settle(forPage = num(0) == 0)()
  println(s.q(b = num(1), a = num(2))(d = num(3)))
  println(s.q(b = num(1), a = num(2))())
  println(s.r(b = num(1), a = "x")())
  println(s.q(b = num(1), a = num(2))(d = num(3), c = num(4)))
  println(s.q(b = num(1), a = num(2))(c = num(3), d = num(4)))
