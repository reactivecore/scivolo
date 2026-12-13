trait P:
  def foo: String = "P"
  def bar(i: Int): String = "P" + i
trait Q:
  def foo: CharSequence = "Q"
  def bar(i: Int): CharSequence = "Q" + i
class C extends P, Q:
  override def foo: String = "C"
  override def bar(i: Int): String = "C" + i
class D extends Q, P:
  override def foo: String = "D"
  override def bar(i: Int): String = "D" + i

object unionjoins:
  def left(p: C | D): String = p.foo
  def right(p: D | C): String = p.foo
  def call(p: C | D): String = p.bar(1)
  def param[T <: C, U <: D](p: T | U): String = p.bar(2)
  inline def inlined(p: C | D): String = p.foo

  def main(args: Array[String]): Unit =
    println(left(C()))
    println(right(D()))
    println(call(D()))
    println(param[C, D](C()))
    println(inlined(D()))
