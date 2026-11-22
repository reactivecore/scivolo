object Closure:
  def apply(meth: String, rhsFn: List[Int] => String, targetType: String = "none"): String =
    s"function $meth ${rhsFn(List(1, 2))} $targetType"
  def apply(meth: String, rhs: String, targetType: String): String =
    s"value $meth $rhs $targetType"
  def apply(meth: Int, rhsFn: Int => Int, targetType: String): String =
    s"int $meth ${rhsFn(3)} $targetType"

@main def namedshapes =
  println(Closure("m", xs => xs.mkString("+"), targetType = "T"))
  println(Closure(meth = "n", rhsFn = xs => xs.size.toString, targetType = "U"))
  println(Closure(targetType = "V", meth = 4, rhsFn = x => x * 2))
  println(Closure("o", rhs = "r", targetType = "W"))
