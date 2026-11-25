package scivolo.programs

import java.io.{ByteArrayOutputStream, File, PrintStream}
import java.lang.reflect.InvocationTargetException
import java.net.URLClassLoader

/** Runs the `main` of each class its arguments name, one after another, an argument `name=dir`
  * loading the class from the class directory `dir` in a class loader of its own; prints `Start`
  * and the argument on one line, then each one's output and then `Mark`, the argument and `ok` or
  * the exception that ended it, on one line.
  */
object Runner:
  val Start = "\u0001program-start "
  val Mark = "\u0001program-end "

  def main(args: Array[String]): Unit =
    val out = System.out
    for name <- args do
      out.println(Start + name)
      out.flush()
      val bytes = ByteArrayOutputStream()
      val capture = PrintStream(bytes, true, "UTF-8")
      System.setOut(capture)
      val ended =
        try
          Console.withOut(capture)(run(name))
          "ok"
        catch case e: Throwable => cause(e).toString.replace('\n', ' ')
        finally System.setOut(out)
      capture.flush()
      out.write(bytes.toByteArray)
      out.println(Mark + name + " " + ended)
    out.flush()

  def run(arg: String): Unit =
    val (name, loader) = arg.split("=", 2) match
      case Array(name, dir) => (name, URLClassLoader(Array(File(dir).toURI.toURL), getClass.getClassLoader))
      case _ => (arg, getClass.getClassLoader)
    Thread.currentThread.setContextClassLoader(loader)
    val main = Class.forName(name, true, loader).getMethod("main", classOf[Array[String]])
    main.invoke(null, Array.empty[String])

  def cause(e: Throwable): Throwable = e match
    case e: InvocationTargetException if e.getCause != null => e.getCause
    case e => e
