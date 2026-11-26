package scivolo.sbtplugin

import sbt._
import sbt.Keys._
import sbt.internal.inc.ZincUtil

/**
 * Compiles a project's main and test Scala sources with Scivolo's scivolo-jvm instead of dotty.
 * Zinc runs Scivolo through its own compiler bridge, which reports the API test discovery reads
 * for the test sources but no dependencies and compiles all sources of the configuration listed
 * in `--scivolo-sources`; the option `--scivolo-stamp` changes with any of those sources, the
 * class path or the distribution, and a changed option makes Zinc compile them all anew.
 */
object ScivoloPlugin extends AutoPlugin {
  override def requires = plugins.JvmPlugin
  override def trigger = noTrigger

  object autoImport {
    val scivoloHome = settingKey[Option[File]](
      "The Scivolo distribution that compiles the main and test sources (default: the environment's SCIVOLO_HOME)"
    )
    val scivoloBridge = taskKey[File]("The compiler bridge jar through which Zinc runs Scivolo")
  }
  import autoImport._

  /** The Scala versions Scivolo compiles. */
  private val ScalaSeries = "3.9."

  override def buildSettings: Seq[Setting[_]] = Seq(
    scivoloHome := sys.env.get("SCIVOLO_HOME").map(file)
  )

  override def projectSettings: Seq[Setting[_]] =
    (scivoloBridge := Bridge.retrieve(dependencyResolution.value, target.value, streams.value.log)) +:
      (compiledByScivolo(Compile, api = false) ++ compiledByScivolo(Test, api = true))

  /**
   * Makes Scivolo compile the Scala sources of `config`; with `api`, its classes that are not
   * local go to Zinc with the API test discovery reads, else all as local classes.
   */
  private def compiledByScivolo(config: Configuration, api: Boolean): Seq[Setting[_]] = Seq(
    config / compile / compilers := {
      val scalac = ZincUtil.scalaCompiler(scalaInstance.value, scivoloBridge.value, classpathOptions.value)
      (config / compile / compilers).value.withScalac(scalac)
    },
    config / compile / scalacOptions ++= {
      val jvm    = scivoloJvm(scivoloHome.value, scalaVersion.value)
      val all    = (config / sources).value
      val listed = target.value / "scivolo" / s"${config.name}-sources.txt"
      IO.writeLines(listed, all.map(_.getAbsolutePath))
      val stamp = Stamp.of(jvm +: (config / dependencyClasspath).value.files, all)
      Seq(
        s"--scivolo-home=${jvm.getParentFile.getParentFile}",
        s"--scivolo-sources=$listed",
        s"--scivolo-stamp=$stamp"
      ) ++ (if (api) Seq("--scivolo-api") else Nil)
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
