package sdbends

case class P(x: Int):
  def y = x
end P

enum Color:
  case Red, Green
end Color

given Ordering[P] with
  def compare(a: P, b: P) = 0
end given

object Q:
  given gq: Ordering[Color] with
    def compare(a: Color, b: Color) = 0
  end gq
  extension (p: P)
    def twice = p.x * 2
  end extension
  var w = 1
  end w
  def end2(end: Int) =
    end
  val z =
    1
  end z
  class R:
    def this(i: Int) =
      this()
    end this
  end R
  def h(x: Int): Int =
    x
  end h
end Q

package object ends2:
  val pv = 1
end ends2

package inner:
  class I
end inner
