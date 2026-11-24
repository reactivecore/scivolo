object chaining:
  extension [A](x: A)
    inline def tap(inline f: A => Unit): x.type = { f(x): Unit; x }
import chaining.*

class Box(var n: Int)

object P:
  var count = 0
  inline def named[T <: Box](inline tree: => T): T =
    tree.tap: t =>
      count += t.n

  def mk(n: Int): Box = new Box(n)
  def f: Int = named(mk(3)).n
