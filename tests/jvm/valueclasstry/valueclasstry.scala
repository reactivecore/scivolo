class Span(val coords: Long) extends AnyVal:
  def guarded(that: Span): Span =
    try this
    catch case _: Throwable => that
  def checked(n: Int, that: Span): Span =
    try { if n > 0 then this else throw RuntimeException() }
    catch case _: RuntimeException => that

object Test:
  def main(args: Array[String]): Unit =
    val big = Span(0x123456789aL)
    println(big.guarded(Span(1L)).coords)
    println(big.checked(1, Span(-0x10000000000L)).coords)
    println(big.checked(0, Span(-0x10000000000L)).coords)
