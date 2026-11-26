package sub

sealed trait Shape
case class Circle(r: Int) extends Shape

class A:
  def f(x: Int): Int = x + 1
  inline def g(x: Int): Int = x * 2

object A:
  given ord: Ordering[A] = Ordering.by(_.f(0))
