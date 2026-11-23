object Boom:
  def unapply(e: Throwable): Option[String] = Option(e.getMessage)

object catchguards:
  def run(n: Int): String =
    try
      if n == 0 then throw new IllegalArgumentException("zero")
      else if n == 1 then throw new IllegalStateException("one")
      else if n == 2 then throw new RuntimeException("two")
      else if n == 3 then throw new IllegalArgumentException("three")
      else "none"
    catch
      case e: IllegalArgumentException if e.getMessage == "zero" => "guarded " + e.getMessage
      case Boom(m) if m == "one" => "extracted " + m
      case e: RuntimeException => "plain " + e.getMessage

  def main(args: Array[String]): Unit =
    for n <- 0 to 4 do println(run(n))
