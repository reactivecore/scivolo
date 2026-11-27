package subset

sealed trait Shape:
  def area: Double

final case class Circle(r: Double) extends Shape:
  def area: Double = 3.0 * r * r

final case class Rect(w: Double, h: Double = 1.0) extends Shape:
  def area: Double = w * h

case object Dot extends Shape:
  def area: Double = 0.0

object Shape:
  def unit: Shape = Circle(1.0)
  given Ordering[Shape] = Ordering.by(_.area)

enum Color(val rgb: Int):
  case Red extends Color(0xff0000)
  case Green extends Color(0x00ff00)
  case Mixed(r: Int, g: Int) extends Color(r << 16 | g << 8)

enum Size:
  case Small, Big

class Counter(start: Int):
  private var n = start
  inline def bump(inline by: Int): Int =
    n += by
    n

object Counter:
  def apply(): Counter = new Counter(0)
