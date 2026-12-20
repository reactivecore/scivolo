class Num(val n: Int)
class Safe(val n: BigInt)

object syntax {
  implicit def ops(lhs: Int): Ops = new Ops(lhs)
  extension (lhs: BigInt) {
    def +(rhs: Safe): BigInt = lhs + rhs.n
    def +(rhs: List[Int]): BigInt = lhs + rhs.sum
  }
}
class Ops(lhs: Int) { def +(rhs: Num): Int = lhs + rhs.n }

@main def inapplicableextensions(): Unit = {
  import syntax.*
  println(1 + new Num(2))
}
