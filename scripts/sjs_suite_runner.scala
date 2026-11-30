package sjssuite

import scala.scalajs.js
import sbt.testing.*

/** Runs the test classes the launcher names in the global `sjsSuiteClasses` with the Scala.js
 *  JUnit framework, one after the other, and prints a tab-separated line at the start and end of
 *  each class and for each event. */
object Runner {
  private def line(fields: String*): Unit =
    println(fields.map(_.replaceAll("[\t\r\n]", " ")).mkString("\t"))

  private val handler = new EventHandler {
    def handle(e: Event): Unit = {
      val test = e.selector() match {
        case t: TestSelector => t.testName()
        case s => s.toString
      }
      val error =
        if (e.throwable().isDefined()) { val t = e.throwable().get(); s"${t.getClass.getName}: ${t.getMessage}" }
        else ""
      line("EVENT", test, e.status().toString, error)
    }
  }

  private val logger = new Logger {
    def ansiCodesSupported(): Boolean = false
    def error(msg: String): Unit = ()
    def warn(msg: String): Unit = ()
    def info(msg: String): Unit = ()
    def debug(msg: String): Unit = ()
    def trace(t: Throwable): Unit = ()
  }

  def main(args: Array[String]): Unit = {
    // MODULE INITIALIZERS
    val classes = js.Dynamic.global.sjsSuiteClasses.asInstanceOf[js.Array[String]].toList
    val framework = new com.novocode.junit.JUnitFramework
    val runner = framework.runner(Array("-a", "-s", "-n"), Array(), null)
    run(runner, framework.fingerprints()(0), classes)
  }

  private def run(runner: sbt.testing.Runner, fingerprint: Fingerprint, classes: List[String]): Unit = classes match {
    case c :: rest =>
      line("START", c)
      val tasks =
        try runner.tasks(Array(new TaskDef(c, fingerprint, false, Array(new SuiteSelector)))).toList
        catch { case t: Throwable => line("EVENT", "", "Error", s"${t.getClass.getName}: ${t.getMessage}"); Nil }
      execute(tasks, () => { line("END", c); run(runner, fingerprint, rest) })
    case Nil =>
      line("DONE")
  }

  private def execute(tasks: List[Task], next: () => Unit): Unit = tasks match {
    case t :: rest => t.execute(handler, Array(logger), _ => execute(rest, next))
    case Nil => next()
  }
}
