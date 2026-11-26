class Meter(val v: Int) extends AnyVal

class Label(val s: String) extends AnyVal

object valueornothing {
  def v1(x: Meter | Nothing): Int = x.v
  def v2(x: Nothing | Meter): Meter | Nothing = new Meter(x.v + 1)
  def v3(x: Label | Nothing): String = x.s
  def v4[A](x: A | Nothing): A = x

  def main(args: Array[String]): Unit = {
    println(v1(Meter(3)))
    println(v2(Meter(4)).v)
    val m: Meter | Nothing = v2(Meter(5))
    println(v1(m))
    println(v3(Label("x")))
    println(v4(Meter(7)).v)
    val ms: List[Meter | Nothing] = List(Meter(8))
    println(v1(ms.head))
  }
}
