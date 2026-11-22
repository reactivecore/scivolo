class Counter:
  private var n = 0
  def inc(): Unit = synchronized { n += 1 }
  def get: Int = synchronized(n)

object Typeargcalls:
  def first[A](xs: List[A]): A = xs.head

  def main(args: Array[String]): Unit =
    val c = new Counter
    c.inc()
    c.inc()
    println(c.get)
    println(first(List("a", "b")))
