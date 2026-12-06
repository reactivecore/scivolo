case class Wrapped(m: String) extends Exception(m)
class Other extends Exception("other")

object catchbinds:
  def run(n: Int): String =
    try
      if n == 0 then throw Wrapped("w")
      else if n == 1 then throw new Other
      else if n == 2 then throw new IllegalStateException("ise")
      else if n == 3 then throw new RuntimeException("rte")
      else "none"
    catch
      case e @ Wrapped(m) => "wrapped " + m + " " + e.getMessage
      case e @ (_: Other | _: IllegalStateException) => "alt " + e.getMessage
      case e @ (f: RuntimeException) => "nested " + e.getMessage + " " + f.getMessage

  def main(args: Array[String]): Unit =
    for n <- 0 to 4 do println(run(n))
    try throw Wrapped("x")
    catch case e @ _ => println("bound " + e.getMessage)
