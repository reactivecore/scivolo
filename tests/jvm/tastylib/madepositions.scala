private case class Stamped[T](ref: T, stamp: Int)

abstract class Base[E]:
  protected def sub(from: E = null.asInstanceOf[E], kind: Int = 0, to: E = null.asInstanceOf[E]): Int

class Hash(bits: Array[Long]):
  def parse(n: Int): (Int, String) = (n, "a")

  def one(n: Int): Int =
    val (a, b) = parse(n)
    a + b.length

  def pair(first: Int, second: String): (Int, String) = (first, second)

  def two(n: Int): Int =
    val (c, d) = pair(second = n.toString, first = n)
    c + d.length

  override def hashCode(): Int =
    var x: Long = 1234L
    var i: Int = 0
    while (i < bits.length) {
      x ^= bits(i) * (i + 1)
      i += 1
    }
    x.toInt

  def fill(xs: Array[Int], i: Int): Unit =
    xs(i) = (i << 2)
    xs(i + 1) = i & (i - 1)

class Holder(value: Int):
  private val stored = value

  assert(stored == value, "mismatch")

  def check(): Unit = assert(stored > 0)

class Ranges[E]:
  def sub(from: E = null.asInstanceOf[E], kind: Int = 0, to: E = null.asInstanceOf[E]): Int = kind

  def k(): Int = 2
  def e(x: E): E = x

  def use(x: E): Int = sub(kind = k(), to = e(x)) + sub(to = e(x), kind = k())
