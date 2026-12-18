/** A small method names a class whose NIR the test deletes, as an optional dependency's. */
class Absent { def color(s: String): String = "absent " + s }

object Printer {
  def available: Boolean = false
  private def colored(s: String): String = new Absent().color(s)
  def print(s: String): String = if (available) colored(s) else "plain " + s
}

object optional {
  def main(args: Array[String]): Unit = {
    println("start")
    println(Printer.print("text"))
  }
}
