trait BF { def f[K, M[K] <: List[K]](m: M[K]): K }
trait BG { def g[F[X] <: Seq[X]](f: F[Int]): Int }
