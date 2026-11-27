ThisBuild / version      := ScivoloVersion((ThisBuild / baseDirectory).value / ".." / "Cargo.toml")
ThisBuild / organization := "net.reactivecore"

val compilerInterfaceVersion = "1.10.1"

lazy val root = (project in file("."))
  .aggregate(bridge, plugin)
  .settings(publish / skip := true)

lazy val bridge = project
  .settings(
    name             := "scivolo-sbt-bridge",
    description      := "The compiler bridge through which sbt's Zinc runs Scivolo",
    crossPaths       := false,
    autoScalaLibrary := false,
    libraryDependencies += "org.scala-sbt" % "compiler-interface" % compilerInterfaceVersion % Provided,
    javacOptions ++= Seq("--release", "8", "-Xlint:-options"),
    Compile / doc / javacOptions := Seq("--release", "8")
  )

lazy val plugin = project
  .enablePlugins(SbtPlugin)
  .settings(
    name        := "sbt-scivolo",
    description := "Compiles the main Scala sources of an sbt project with Scivolo",
    Compile / sourceGenerators += Def.task {
      val file = (Compile / sourceManaged).value / "scivolo" / "Version.scala"
      IO.write(
        file,
        s"""package scivolo.sbtplugin
           |
           |private[sbtplugin] object Version {
           |  val value = "${version.value}"
           |}
           |""".stripMargin
      )
      Seq(file)
    },
    scriptedLaunchOpts ++= Seq("-Xmx1024M", s"-Dplugin.version=${version.value}"),
    scriptedLaunchOpts ++= Seq("sbt.boot.directory", "sbt.ivy.home").flatMap(k => sys.props.get(k).map(v => s"-D$k=$v")),
    scriptedBufferLog := false,
    scripted          := scripted.dependsOn(bridge / publishLocal).evaluated
  )
