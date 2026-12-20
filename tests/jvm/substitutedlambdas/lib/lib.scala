package lib
trait Eff[-R, +A]
trait Icpt[F[_]]
final case class Plain[R](is: List[Icpt[[X] =>> Eff[R, X]]], size: Int)
object Plain { def default[R]: Plain[R] = Plain[R](Nil, 1) }
final case class Pairs[R](is: List[Icpt[[X] =>> Eff[R, List[X]]]], size: Int)
object Nested {
  val first = make(make[Int](List(1)).is).is
  def make[R](r: List[R]): Plain[R] = Plain[R](Nil, r.size)
}
