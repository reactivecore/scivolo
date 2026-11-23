class Span(val coords: Long) extends AnyVal:
  def exists: Boolean = coords != 0L
  def orElse(that: Span): Span = if this.exists then this else that
  def pick(n: Int, that: Span): Span = n match
    case 0 => this
    case 1 => that
    case _ => throw IllegalArgumentException(n.toString)

object Test:
  def main(args: Array[String]): Unit =
    val big = Span(0x123456789aL)
    println(Span(0L).orElse(big).coords)
    println(big.orElse(Span(7L)).coords)
    println(big.pick(0, Span(-0x10000000000L)).coords)
    println(big.pick(1, Span(-0x10000000000L)).coords)
