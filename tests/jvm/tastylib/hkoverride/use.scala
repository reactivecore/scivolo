object Use {
  class F1 extends BF { def f[K, M[K] <: List[K]](m: M[K]): K = m.head }
  class F2 extends BF { def f[A, N[X] <: List[X]](m: N[A]): A = m.last }
  class G1 extends BG { def g[F[X] <: Seq[X]](f: F[Int]): Int = f.head }
  def main(args: Array[String]): Unit = {
    val b: BF = new F2
    println(new F1().f[Int, List](List(1, 2)))
    println(b.f[Int, List](List(1, 2)))
    println((new G1: BG).g[Vector](Vector(3, 4)))
  }
}
