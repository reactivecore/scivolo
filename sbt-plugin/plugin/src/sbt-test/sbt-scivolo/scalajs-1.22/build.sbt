name := "hello"

scalaVersion := "3.9.0"

scalaJSUseMainModuleInitializer := true

enablePlugins(ScalaJSPlugin, ScivoloPlugin)

// The class directory and the linker's output at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Compile / fastLinkJS / scalaJSLinkerOutputDirectory := baseDirectory.value / "target/scala-3.9.0/hello-fastopt"
