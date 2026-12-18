ThisBuild / version      := ScivoloVersion((ThisBuild / baseDirectory).value / ".." / "Cargo.toml")
ThisBuild / organization := "net.reactivecore"

val compilerInterfaceVersion = "1.10.1"

/** The Scala versions of sbt 1 and sbt 2 plugins, and the sbt 2 version the plugin is built against. */
val scala212    = "2.12.21"
val scala3      = "3.8.4"
val sbt2Version = "2.0.12"

/** The sbt-scala-native whose Native projects Scivolo links: that of its runtime libraries (ADR 0161). */
val scalaNativeVersion = "0.5.13"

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
    scalaVersion       := scala212,
    crossScalaVersions := Seq(scala212, scala3),
    scalacOptions ++= (if (scalaBinaryVersion.value == "2.12") Seq("-Xsource:3") else Nil),
    addSbtPlugin("org.scala-native" % "sbt-scala-native" % scalaNativeVersion),
    pluginCrossBuild / sbtVersion := {
      val sbt1 = sbtVersion.value
      scalaBinaryVersion.value match {
        case "2.12" => sbt1
        case _      => sbt2Version
      }
    },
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
