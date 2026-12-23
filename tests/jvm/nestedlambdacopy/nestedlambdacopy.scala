trait Eff[-R, +A]
trait Icpt[F[_]]
final case class Plain[R](is: List[Icpt[[X] =>> Eff[R, X]]], size: Int)
object NestCopy {
  def mk[R](r: List[R]): Plain[R] = Plain[R](Nil, 1)
  val p0: Plain[Int] = mk[Int](List(1))
  val o = mk(p0.is)
  val w = o.copy(size = 3)
  def main(a: Array[String]): Unit = println(w.size)
}
