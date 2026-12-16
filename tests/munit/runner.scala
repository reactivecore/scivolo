// Runs the MUnit suites named in full by the arguments through MUnit's test framework, prints a line
// per test and exits with 1 if one failed.

import sbt.testing.*

class Printer extends Logger:
  def ansiCodesSupported(): Boolean = false
  def error(msg: String): Unit = println(msg)
  def warn(msg: String): Unit = println(msg)
  def info(msg: String): Unit = println(msg)
  def debug(msg: String): Unit = ()
  def trace(t: Throwable): Unit = t.printStackTrace()

@main def munitrunner(suites: String*): Unit =
  val framework = new munit.Framework
  val runner = framework.runner(Array(), Array(), null)
  val fingerprint = framework.fingerprints().head
  var failed = 0
  val handler: EventHandler = event =>
    println(s"${event.status()} ${event.fullyQualifiedName()} ${event.selector()}")
    if event.status() == Status.Failure || event.status() == Status.Error then failed += 1
  def execute(tasks: Array[Task]): Unit =
    tasks.foreach(task => execute(task.execute(handler, Array(new Printer))))
  execute(runner.tasks(suites.map(s => new TaskDef(s, fingerprint, true, Array(new SuiteSelector))).toArray))
  println(runner.done())
  System.exit(if failed == 0 then 0 else 1)
