class ULong(val l: Long) extends AnyVal
object ULong {
  def apply(n: Long): ULong = new ULong(n)
  def apply(s: String): ULong = new ULong(s.toLong)
  def pick(n: Long, d: Long): ULong = ULong(if (n >= 0 || n < d) 0 else 1)
}
object O:
  def long(n: Long): String = s"long $n"
  def over(n: Long): String = s"over long $n"
  def over(s: String): String = s"over string $s"
  def wide(n: Double): String = s"wide double $n"
  def wide(s: String): String = s"wide string $s"
  def both(n: Long): String = s"both long $n"
  def both(n: Double): String = s"both double $n"
  def exact(n: Int): String = s"exact int $n"
  def exact(n: Long): String = s"exact long $n"
@main def unionargs(): Unit =
  val c = "x".length == 1
  println(O.long(if c then 0 else 1))
  println(O.over(if c then 0 else 1))
  println(O.wide(if c then 0 else 1))
  println(O.both(if c then 0 else 1))
  println(O.exact(if c then 0 else 1))
  println(O.over(c match { case true => 2; case false => 3 }))
  println(ULong.pick(-1, -2).l)
