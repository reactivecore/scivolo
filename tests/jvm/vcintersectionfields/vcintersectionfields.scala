object vcintersectionfields:
  final case class Lng(v: Long) extends AnyVal
  case class C11(a: Lng & Product)
  case class C2(a: Product & Lng)
  case class C3(a: Lng & Serializable, b: Int)

  def main(args: Array[String]): Unit =
    println(C11(Lng(1)) == C11(Lng(1)))
    println(C11(Lng(1)) == C11(Lng(2)))
    println(C2(Lng(3)) == C2(Lng(3)))
    println(C3(Lng(4), 1) == C3(Lng(4), 1))
    println(C3(Lng(4), 1) == C3(Lng(4), 2))
    println(C11(Lng(5)).hashCode == C11(Lng(5)).hashCode)
