package lib

trait T { type F[_] <: Iterable[?] }

object L {
  def g(t: T { type F[x] <: List[x] })(x: t.F[Int]): Int = x.head
  def len(t: T { type F[x] <: List[x] })(x: t.F[Int]): Int = x.length
}
