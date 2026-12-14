import lib.{Output, Server}

case class Valued[O](output: Output[O], value: O)

object tastywildcards:
  def valued(server: Server.Full[?]): String =
    val v = Valued(server.output, server.value)
    s"${v.output.name}: ${v.value}"

  def main(args: Array[String]): Unit =
    println(valued(Server.of("n", 1)))
    println(valued(Server.of("s", "text")))
