name := "hello"

scalaVersion := "3.9.0"

scalaJSUseMainModuleInitializer := true

libraryDependencies += "org.scalameta" %%% "munit" % "1.0.4" % Test

enablePlugins(ScalaJSPlugin, ScivoloPlugin)

TaskKey[Unit]("checkCompiledByScivolo") := {
  val options = (Compile / compile / scalacOptions).value
  assert(options.exists(_.startsWith("--scivolo-home=")), options.mkString(" "))
  assert(options.contains("--scivolo-scalajs=1.22.0"), options.mkString(" "))
}
