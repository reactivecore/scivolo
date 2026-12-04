private case class Stamped[T](ref: T, stamp: Int)

abstract class Base[E]:
  protected def sub(from: E = null.asInstanceOf[E], kind: Int = 0, to: E = null.asInstanceOf[E]): Int

class Hash(bits: Array[Long]):
  def parse(n: Int): (Int, String) = (n, "a")

  def one(n: Int): Int =
    val (a, b) = parse(n)
    a + b.length

  override def hashCode(): Int =
    var x: Long = 1234L
    var i: Int = 0
    while (i < bits.length) {
      x ^= bits(i) * (i + 1)
      i += 1
    }
    x.toInt

class Ranges[E]:
  def sub(from: E = null.asInstanceOf[E], kind: Int = 0, to: E = null.asInstanceOf[E]): Int = kind

  def k(): Int = 2
  def e(x: E): E = x

  def use(x: E): Int = sub(kind = k(), to = e(x)) + sub(to = e(x), kind = k())
