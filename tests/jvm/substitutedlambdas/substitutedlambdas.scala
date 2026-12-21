import lib.*

object Substitutedlambdas {
  val q: Plain[Int] = Plain.apply[Int](List(new Icpt[[X] =>> Eff[Int, X]] {}), 2)
  val r = q.copy(is = new Icpt[[X] =>> Eff[Int, X]] {} :: q.is)
  val pairs = Pairs[Int](List(new Icpt[[X] =>> Eff[Int, List[X]]] {}), 3)

  val nested: List[Icpt[[X] =>> Eff[Icpt[[Y] =>> Eff[Int, Y]], X]]] = Nested.first

  def main(args: Array[String]): Unit = {
    println(Plain.default[Any].copy(size = 4).size)
    println(r.is.size + r.size)
    println(pairs.copy(is = new Icpt[[X] =>> Eff[Int, List[X]]] {} :: pairs.is).is.size)
    println(nested.size)
  }
}
