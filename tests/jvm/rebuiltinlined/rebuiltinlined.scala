object Local {
  inline def inc(inline x: Int): Int = x + 1
  inline def twice(x: Int): Int = x + x
  inline def pair(a: Int, b: String): (Int, String) = (a, b)
}

object Trace {
  /** The line of this file `f` fails at. */
  def line(f: => Int): String =
    try f.toString
    catch {
      case e: ArithmeticException =>
        val own = e.getStackTrace.toList.filter(e => e.getFileName == "rebuiltinlined.scala")
        own.head.getLineNumber.toString
    }
}

@main def rebuiltinlined(): Unit = {
  var n = 0
  def next(): Int = { n += 1; n }

  println(Rebuild.tenfold(Inlines.inc(1)))
  println(Rebuild.tenfold(Inlines.twice(next())))
  println(Rebuild.tenfold(Inlines.inc(Inlines.twice(next() + 2))))
  println(Rebuild.copied(Inlines.inc(1)))
  println(Rebuild.copied(Inlines.twice(next())))
  println(Rebuild.bound(next()))
  println(Rebuild.bound(Inlines.twice(next())))
  println(Rebuild.outer(Inlines.inc(next())))
  println(n)

  println(Rebuild.seen(Local.inc(1)))
  println(Rebuild.seen(Local.twice(next())))
  println(Rebuild.seen(Local.pair(next(), "a")))

  println(Trace.line {
    Rebuild.tenfold(
      Inlines.inc(
        1 / (n - n)
      )
    )
  })
  println(Trace.line {
    Rebuild.copied(
      Inlines.twice(
        1 / (n - n)
      )
    )
  })
}
