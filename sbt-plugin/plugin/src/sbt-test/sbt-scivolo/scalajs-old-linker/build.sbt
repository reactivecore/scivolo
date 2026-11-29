scalaVersion := "3.9.0"

enablePlugins(ScalaJSPlugin, ScivoloPlugin)

TaskKey[Unit]("checkRefused") := {
  val messages = (Compile / compile).result.value match {
    case Inc(i) =>
      Incomplete.allExceptions(i).toSeq.flatMap {
        case e: xsbti.CompileFailed => e.problems.toSeq.map(_.message)
        case e                      => Seq(e.toString)
      }
    case Value(_) => sys.error("compiled for a linker older than the Scala.js IR")
  }
  val expected = "Scala.js 1.21.0 cannot link the Scala.js IR 1.22 that Scivolo writes"
  assert(messages.exists(_.contains(expected)), messages.mkString("\n"))
}
