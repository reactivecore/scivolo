trait Default[T] {
  type Out
  def value: Out
}

object Default {
  private def of[T, O](v: => O): Default[T] { type Out = O } = new Default[T] {
    type Out = O
    lazy val value: Out = v
  }
  private def same[T, O](d: Default[T] { type Out = O })(o: O): (O, O) = (d.value, o)
  private def mapped[F[_], A](fa: F[A], f: [X] => F[X] => Int): Int = f(fa)

  inline def make[T](n: Int): Default[T] = of(n)
  inline def both[T](n: Int, m: Int): (Int, Int) = same(of[T, Int](n))(m)
  inline def size(l: List[String]): Int = mapped(l, [X] => (x: List[X]) => x.size)
}

trait Conv[A] {
  type In
  def make(t: In): A
}

trait Low {
  inline def convert[A](using m: Conv[A])(t: m.In): A = from(t)
  protected def from[A](using m: Conv[A])(t: m.In): A = m.make(t)
  inline def twice[A](m: Conv[A])(t: m.In): List[A] = all(m)(t, t)
  protected def all[A](m: Conv[A])(ts: m.In*): List[A] = ts.map(t => m.make(t)).toList
}

object Api extends Low

given conv: Conv[Int] with {
  type In = String
  def make(t: String): Int = t.length
}

@main def inlineaccessortypes(): Unit = {
  println(Default.make[String](3).value)
  println(Default.both[String](1, 2))
  println(Default.size(List("a", "b")))
  println(Api.convert[Int]("abc"))
  println(Api.twice(conv)("ab"))
}
