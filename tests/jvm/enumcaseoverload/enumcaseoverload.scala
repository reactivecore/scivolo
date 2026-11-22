enum IndentWidth:
  case Run(ch: Char, n: Int)
  case Conc(l: IndentWidth, r: Run)

object IndentWidth:
  def Run(ch: Char, n: Int): Run =
    println("method Run")
    new Run(ch, n)
  val Zero = Run(' ', 0)
  def one(n: Int): IndentWidth = Run('x', n)

@main def enumcaseoverload =
  println(IndentWidth.Zero)
  println(IndentWidth.one(3))
