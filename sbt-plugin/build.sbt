ThisBuild / version      := ScivoloVersion((ThisBuild / baseDirectory).value / ".." / "Cargo.toml")
ThisBuild / organization := "net.reactivecore"

ThisBuild / sonatypeCredentialHost := xerial.sbt.Sonatype.sonatypeCentralHost
ThisBuild / licenses               := Seq("Apache-2.0" -> url("https://www.apache.org/licenses/LICENSE-2.0.txt"))
ThisBuild / homepage               := Some(url("https://github.com/reactivecore/scivolo"))
ThisBuild / scmInfo                := Some(
  ScmInfo(
    url("https://github.com/reactivecore/scivolo"),
    "scm:git:https://github.com/reactivecore/scivolo.git",
    "scm:git:git@github.com:reactivecore/scivolo.git"
  )
)
ThisBuild / credentials ++= (for {
  user     <- sys.env.get("SONATYPE_USERNAME")
  password <- sys.env.get("SONATYPE_PASSWORD")
} yield Credentials("Sonatype Nexus Repository Manager", "central.sonatype.com", user, password)).toSeq
ThisBuild / developers := List(
  Developer("nob13", "Norbert Schultz", "norbert.schultz@reactivecore.de", url("https://www.reactivecore.de"))
)

/**
 * Publishes into the local bundle that `sonatypeBundleRelease` uploads, also a snapshot, which
 * thus never reaches a remote repository.
 */
val bundleSettings = Seq(
  sonatypeBundleDirectory := (ThisBuild / baseDirectory).value / "target" / "sonatype-staging" / version.value,
  publishTo               := Some(Resolver.file("sonatype-local-bundle", sonatypeBundleDirectory.value))
)

val compilerInterfaceVersion = "1.10.1"

/** The Scala versions of sbt 1 and sbt 2 plugins, and the sbt 2 version the plugin is built against. */
val scala212    = "2.12.21"
val scala3      = "3.8.4"
val sbt2Version = "2.0.12"

/** The sbt-scala-native whose Native projects Scivolo links: that of its runtime libraries (ADR 0161). */
val scalaNativeVersion = "0.5.13"

lazy val root = (project in file("."))
  .aggregate(bridge, plugin)
  .settings(bundleSettings)
  .settings(publish / skip := true)

lazy val bridge = project
  .settings(bundleSettings)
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
  .settings(bundleSettings)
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
