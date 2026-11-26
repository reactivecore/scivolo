package giv

trait Show[A]:
  def show(a: A): String

case class Point(x: Int, y: Int)

object Point:
  given Show[Point] with
    def show(p: Point): String = s"${p.x},${p.y}"

def render[A](a: A)(using s: Show[A]): String = s.show(a)

class Uses:
  def text: String = render(Point(1, 2))
  def summoned: Show[Point] = summon[Show[Point]]
