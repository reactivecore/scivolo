package scivolo.sbtplugin

import sbt._
import sbt.Keys._
import sbt.internal.inc.ZincUtil

/**
 * Compiles a project's main Scala sources with Scivolo's scivolo-jvm instead of dotty; test
 * sources stay with dotty. Zinc runs Scivolo through its own compiler bridge, which reports no
 * API or dependencies and compiles all main sources listed in `--scivolo-sources`; the option
 * `--scivolo-stamp` changes with any main source, the class path or the distribution, and a
 * changed option makes Zinc compile all main sources anew.
 */
object ScivoloPlugin extends AutoPlugin {
  override def requires = plugins.JvmPlugin
  override def trigger = noTrigger

  object autoImport {
    val scivoloHome = settingKey[Option[File]](
      "The Scivolo distribution that compiles the main sources (default: the environment's SCIVOLO_HOME)"
    )
    val scivoloBridge = taskKey[File]("The compiler bridge jar through which Zinc runs Scivolo")
  }
  import autoImport._

  /** The Scala versions Scivolo compiles. */
  private val ScalaSeries = "3.9."

  override def buildSettings: Seq[Setting[_]] = Seq(
    scivoloHome := sys.env.get("SCIVOLO_HOME").map(file)
  )

  override def projectSettings: Seq[Setting[_]] = Seq(
    scivoloBridge := Bridge.retrieve(dependencyResolution.value, target.value, streams.value.log),
    Compile / compile / compilers := {
      val scalac = ZincUtil.scalaCompiler(scalaInstance.value, scivoloBridge.value, classpathOptions.value)
      (Compile / compile / compilers).value.withScalac(scalac)
    },
    Test / compilers := (ThisProject / Zero / Zero / compilers).value,
    Compile / compile / scalacOptions ++= {
      val jvm = scivoloJvm(scivoloHome.value, scalaVersion.value)
      val main = (Compile / sources).value
      val listed = target.value / "scivolo" / "sources.txt"
      IO.writeLines(listed, main.map(_.getAbsolutePath))
      val stamp = Stamp.of(jvm +: (Compile / dependencyClasspath).value.files, main)
      Seq(
        s"--scivolo-home=${jvm.getParentFile.getParentFile}",
        s"--scivolo-sources=$listed",
        s"--scivolo-stamp=$stamp"
      )
    }
  )

  /** Determines scivolo-jvm of distribution `home`, refusing Scala versions Scivolo does not compile. */
  private def scivoloJvm(home: Option[File], scalaVersion: String): File = {
    if (!scalaVersion.startsWith(ScalaSeries)) {
      throw new MessageOnlyException(s"Scivolo compiles Scala ${ScalaSeries}x, not $scalaVersion")
    }
    val dir = home.getOrElse(
      throw new MessageOnlyException("No Scivolo distribution: set scivoloHome or SCIVOLO_HOME")
    )
    val jvm = dir.getAbsoluteFile / "bin" / "scivolo-jvm"
    if (!jvm.isFile) {
      throw new MessageOnlyException(s"No Scivolo distribution at $dir: $jvm is missing")
    }
    jvm
  }
}
