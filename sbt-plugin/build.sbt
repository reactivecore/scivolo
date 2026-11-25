import xerial.sbt.Sonatype.GitHubHosting
import xerial.sbt.Sonatype.sonatypeCentralHost

// A tag `vX.Y.Z` of the release workflow gives the version X.Y.Z.
val releaseVersion: Option[String] = sys.env
  .get("GITHUB_REF")
  .filter(_.startsWith("refs/tags/v"))
  .map(_.stripPrefix("refs/tags/v"))

ThisBuild / version                := releaseVersion.getOrElse("0.0.0-SNAPSHOT")
ThisBuild / organization           := "net.reactivecore"
ThisBuild / sonatypeCredentialHost := sonatypeCentralHost

val compilerInterfaceVersion = "1.10.1"

def publishSettings = Seq(
  publishTo               := sonatypePublishToBundle.value,
  sonatypeBundleDirectory := (ThisBuild / baseDirectory).value / "target" / "sonatype-staging" / version.value,
  licenses                := Seq("Apache-2.0" -> url("https://www.apache.org/licenses/LICENSE-2.0.txt")),
  homepage                := Some(url("https://github.com/reactivecore/scivolo")),
  sonatypeProjectHosting  := Some(GitHubHosting("reactivecore", "scivolo", "contact@reactivecore.de")),
  developers              := List(
    Developer(
      id = "nob13",
      name = "Norbert Schultz",
      email = "norbert.schultz@reactivecore.de",
      url = url("https://www.reactivecore.de")
    )
  )
)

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
    Compile / doc / javacOptions := Seq("--release", "8"),
    publishSettings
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
    scriptedBufferLog := false,
    scripted          := scripted.dependsOn(bridge / publishLocal).evaluated,
    publishSettings
  )
