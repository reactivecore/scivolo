name := "hello"

scalaVersion := "3.9.0"

scalaJSUseMainModuleInitializer := true

semanticdbEnabled := true
Compile / semanticdbTargetRoot := baseDirectory.value / "target/meta"

libraryDependencies += "org.scalameta" % "munit_sjs1_3" % "1.0.4" % Test

enablePlugins(ScalaJSPlugin, ScivoloPlugin)

// The class directories and the linker's output at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"
Compile / fastLinkJS / scalaJSLinkerOutputDirectory := baseDirectory.value / "target/scala-3.9.0/hello-fastopt"

TaskKey[Unit]("checkCompiledByScivolo") := {
  val options = (Compile / compile / scalacOptions).value
  assert(options.exists(_.startsWith("--scivolo-home=")), options.mkString(" "))
  assert(options.contains("-scalajs"), options.mkString(" "))
}
