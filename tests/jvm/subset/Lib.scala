package subset

val greeting: String = "hello"

def twice(x: Int): Int = x * 2

inline def square(inline x: Int): Int = x * x

inline def describe[A](a: A): String = inline a match
  case _: Int => s"int $a"
  case _ => s"other $a"

opaque type Meters = Double

object Meters:
  def apply(d: Double): Meters = d
  extension (m: Meters)
    def value: Double = m
    def +(o: Meters): Meters = m + o

trait Show[A]:
  def show(a: A): String

given Show[Int] with
  def show(a: Int): String = s"#$a"

given showShape: Show[Shape] = s => s"shape ${s.area}"

extension [A](a: A)(using s: Show[A]) def shown: String = s.show(a)
