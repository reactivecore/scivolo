case class R(w: Double, h: Double = 1.0)

enum C:
  case Red, Green

enum K:
  case A
  case B(i: Int)

enum G[+T]:
  case X, Y

class Box(val content: String):
  def get: String = content

object Exports:
  private val impl = Box("boxed")
  export impl.{content as _, *}

object Meters:
  extension (m: Double)
    def value: Double = m
    def plus(o: Double): Double = m + o

object Parts:
  extension [T](xs: List[T])
    def second: T = xs.tail.head
    def firstOr(d: T): T = xs.headOption.getOrElse(d)
  extension (f: Int => Int)
    def ap(i: Int): Int = f(i)
    def ap2(i: Int): Int = f(f(i))
  extension (xs: Int*)
    def total: Int = xs.sum
    def items: Int = xs.length
