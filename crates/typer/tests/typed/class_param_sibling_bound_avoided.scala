class Q[A, +B <: List[A]](val get: B, val opt: Option[B])
class H[A, B <: List[A]](val get: B)
class N[A, -B >: List[A]](val f: B => Int)
class F[+B <: F[B]](val get: B)
class R[A, +B <: Seq[Int]](val get: B)

object Rebase {
  def q1(l: List[Q[Int, ?]]) = l.map(_.get)
  def q2(l: List[Q[Int, ?]]) = l.map(_.opt)
  def q3(l: List[Q[Int, ? <: List[Int]]]) = l.map(_.get)
  def h1(l: List[H[Int, ?]]) = l.map(_.get)
  def n1(l: List[N[Int, ?]]) = l.map(_.f)
  def f1(l: List[F[?]]) = l.map(_.get)
  def r1(l: List[R[Int, ?]]) = l.map(_.get)
  def b1(q: Q[Int, ?]) = { val x = q; x.get }
}
