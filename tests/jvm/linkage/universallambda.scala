sealed trait UlResult extends Any
case class UlDef(v: Int) extends AnyVal with UlResult
case class UlUndef(msg: String) extends UlResult

object universallambda {
  def at(xs: List[Int], i: Int): UlResult =
    xs.lift(i).map(UlDef.apply).getOrElse(UlUndef(s"out of bounds $i"))

  def main(args: Array[String]): Unit = {
    println(at(List(1, 2), 1))
    println(at(List(1, 2), 5))
  }
}
