import scala.language.implicitConversions

class Q:
  def foo(f: Int => Int): Int = f(1)
  def foo(s: String): Int = s.length

class Box(val n: Int):
  def twice(s: String): Int = s.length

class Ops(b: Box):
  def twice(f: Int => Int): Int = f(f(b.n))

given Conversion[Box, Ops] = Ops(_)

object Test:
  val overloaded = Q().foo((x: Int) => { val y = x; y * 2 })
  val viewed = Box(1).twice((x: Int) => { val y = { val z = x; z + 1 }; y })
