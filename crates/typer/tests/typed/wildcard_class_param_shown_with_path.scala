class Box[A]:
  def setTo(a: A): Int = 1

object Test:
  val bw: Box[? >: Int] = new Box[Int]
  def f = bw.setTo("bar")
