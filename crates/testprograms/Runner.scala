package scivolo.programs

import java.io.{ByteArrayOutputStream, PrintStream}

/** Runs test programs one after another, each program's `ProgramRun` calling `run`. */
object Runner:
  val Mark = "\u0001program-end "

  /** Runs `main`, then prints its output and `Mark`, `name` and `ok` or the exception that ended
    * it, on one line.
    */
  def run(name: String, main: () => Unit): Unit =
    val out = System.out
    val bytes = ByteArrayOutputStream()
    val capture = PrintStream(bytes, true, "UTF-8")
    System.setOut(capture)
    val ended =
      try
        Console.withOut(capture)(main())
        "ok"
      catch case e: Throwable => e.toString.replace('\n', ' ')
      finally System.setOut(out)
    capture.flush()
    out.print(bytes.toString("UTF-8"))
    out.println(Mark + name + " " + ended)
    out.flush()
