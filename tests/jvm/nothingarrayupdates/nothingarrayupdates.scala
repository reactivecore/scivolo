def nie(body: => Any): Unit =
  println(try body catch case e: NotImplementedError => "nie")

class Couple(val a: Long, val s: String)

def returned(p: String): String =
  new Couple((return p), try p + 2 catch case e: IllegalStateException => p).s

@main def nothingarrayupdates(): Unit =
  val longs = Array(1L)
  val ints = Array(1)
  nie(longs(0) = (??? : Nothing))
  nie(ints(0) = (??? : Nothing))
  nie(ints(0) = ???)
  println(try { longs(0) = (??? : Nothing); "x" } catch case _: NotImplementedError => longs(0))
  println(returned("r1"))
  nie(???.getClass.getMethods.length)
