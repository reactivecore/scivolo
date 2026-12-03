trait A:
  def m(p: Int, q: Int): String
trait B:
  type T
  def m(q: Int, p: Int): String
class C extends A, B:
  type T = Int
  def m(x: Int, y: Int): String = s"$x $y"

@main def andrefined(): Unit =
  val plain: A & B = new C
  val whole: (A & B) { type T = Int } = new C
  val right: A & (B { type T = Int }) = new C
  val left: (B { type T = Int }) & A = new C
  println(plain.m(p = 1, q = 2))
  println(whole.m(p = 1, q = 2))
  println(right.m(p = 1, q = 2))
  println(left.m(p = 1, q = 2))
