import scala.scalanative.unsafe.*

/** Exceptions thrown out of exported functions that C calls: on the thread of the Scala code that
 *  called C, past the C code; on a thread C created, the program stops.
 */
object exportthrow {
  @exported("scivolo_thrower") def thrower(x: CInt): CInt =
    if (x < 0) throw new RuntimeException("neg " + x) else x * 2
  @exported("scivolo_note") def note(x: CInt): Unit = println("note " + x)

  @extern object c {
    def rv_via_c(x: CInt): CInt = extern
    @blocking def rv_on_thread(x: CInt): CInt = extern
  }

  def main(args: Array[String]): Unit = {
    if (args.nonEmpty) {
      c.rv_on_thread(-2)
      println("joined")
    }
    println(c.rv_via_c(5))
    try println(c.rv_via_c(-1))
    catch { case e: RuntimeException => println("caught " + e.getMessage) }
    println(c.rv_via_c(7))
  }
}
