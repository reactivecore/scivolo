package imp

object Defs:
  type Id = Int
  type Pair[A] = (A, A)
  val zero: Id = 0
  def twice(x: Int): Int = x * 2
  def twice(s: String): String = s + s
  class Inner

object Forwarded:
  def hello: String = "hello"
