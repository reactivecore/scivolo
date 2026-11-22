trait Base {
  def f[A, C1[X] <: Seq[X], C2[X] <: C1[X], C3[X] <: C2[X], C4[X] <: C3[X], C5[X] <: C4[X], C6[X] <: C5[X], C7[X] <: C6[X], C8[X] <: C7[X], C9[X] <: C8[X], C10[X] <: C9[X], C11[X] <: C10[X]](in: C11[A]): C11[A]
  def g[A <: Comparable[A], B <: A](a: B): A
}

object Test {
  def test(b: Base) = {
    b.f[Int, Seq, Seq, Seq, Seq, Seq, Seq, Seq, Seq, Seq, Seq, List](List(1))
    b.g[String, String]("x")
  }
}
