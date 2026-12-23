trait Eff[-R, +A]
trait Icpt[F[_]]
final case class Plain[R](is: List[Icpt[[X] =>> Eff[R, X]]], size: Int)
object NestTyped {
  def mk[R](r: List[R]): Plain[R] = Plain[R](Nil, 1)
  val first = mk(mk[Int](List(1)).is).is
  val a: List[Icpt[[X] =>> Eff[Icpt[[Y] =>> Eff[Int, Y]], X]]] = first
  def main(x: Array[String]): Unit = println(a.size)
}
