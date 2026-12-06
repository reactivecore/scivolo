case class Wrapped(m: String) extends Exception(m)

object catchnestedbinds:
  def nested(n: Int): String =
    try if n == 0 then throw Wrapped("w") else "none"
    catch case e @ (f @ _) => "nested " + e.getMessage + " " + (e eq f)

  def deeper(n: Int): String =
    try if n == 0 then throw new IllegalStateException("ise") else "none"
    catch
      case _: IllegalArgumentException => "iae"
      case e @ (f @ (g @ _)) => "deeper " + g.getMessage + " " + (e eq g) + " " + (f eq g)

  def main(args: Array[String]): Unit =
    println(nested(0))
    println(nested(1))
    println(deeper(0))
