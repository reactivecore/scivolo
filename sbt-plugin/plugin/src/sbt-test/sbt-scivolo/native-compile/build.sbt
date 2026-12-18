// No enablePlugins(ScivoloPlugin): Scivolo compiles and links the Scala Native projects by itself.
ThisBuild / scalaVersion := "3.9.0"

// The Native project of a cross project: its own sources and those shared with other platforms.
lazy val core = project
  .in(file("core/native"))
  .enablePlugins(ScalaNativePlugin)
  .settings(
    common,
    Compile / unmanagedSourceDirectories += baseDirectory.value / "../shared/src/main/scala",
    semanticdbEnabled := true,
    Compile / semanticdbTargetRoot := (Compile / classDirectory).value
  )

lazy val app = project
  .dependsOn(core)
  .enablePlugins(ScalaNativePlugin)
  .settings(common, libraryDependencies += "org.scalameta" % "munit_native0.5_3" % "1.3.6" % Test)

lazy val checkCompiledByScivolo = taskKey[Unit](
  "Checks that scivolo-aot compiles the project without Scala Native's compiler plugin, and that its classes are NIR and TASTy files only"
)

lazy val checkOutput = inputKey[Unit]("Checks what the main executable prints")

lazy val common = Seq(
  incOptions ~= (_.withRecompileAllFraction(1.0)),
  // The class directories at sbt 1's paths, in sbt 2 too.
  Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes",
  Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes",
  checkCompiledByScivolo := {
    val options = (Compile / compile / scalacOptions).value
    assert(options.contains("--scivolo-native"), options.mkString(" "))
    assert(!options.exists(o => o.startsWith("-Xplugin") || o.startsWith("-P:")), options.mkString(" "))
    assert(!libraryDependencies.value.exists(_.name == "nscplugin"), libraryDependencies.value.mkString(" "))
    val classes = (Compile / classDirectory).value
    val names = (classes ** "*.*").get().map(_.getName)
    assert(names.exists(_.endsWith(".nir")) && names.exists(_.endsWith(".tasty")), names.mkString(" "))
    assert(!names.exists(_.endsWith(".class")), names.mkString(" "))
  },
  checkOutput := {
    val expected = Def.spaceDelimited().parsed.mkString(" ")
    val exe = crossTarget.value / moduleName.value
    val out = scala.sys.process.Process(exe.getAbsolutePath).!!
    assert(out == expected + "\n", s"$exe printed: $out")
  }
)
