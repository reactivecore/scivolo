package scivolo.sbtplugin

import sbt._
import sbt.Keys._
import sbt.internal.inc.ZincUtil

/**
 * Compiles a project's main and test Scala sources with Scivolo's scivolo-jvm instead of dotty, or
 * with scivolo-js where sbt-scalajs compiles for Scala.js (dotty's `-scalajs`).
 * Zinc runs Scivolo through its own compiler bridge on the sources it invalidates, which reports
 * the classes' API hashes, dependencies and used names for Zinc's incremental compilation; the
 * option `--scivolo-stamp` changes with the distribution, and a changed option makes Zinc compile
 * all sources anew.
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
      (compiledByScivolo(Compile) ++ compiledByScivolo(Test))

  /** Makes Scivolo compile the Scala sources of `config`, its classes going to Zinc with their API. */
  private def compiledByScivolo(config: Configuration): Seq[Setting[_]] = Seq(
    config / compile / compilers := {
      val scalac = ZincUtil.scalaCompiler(scalaInstance.value, scivoloBridge.value, classpathOptions.value)
      (config / compile / compilers).value.withScalac(scalac)
    },
    config / compile / scalacOptions ++= {
      val scalaJs = (config / scalacOptions).value.contains(ScalaJsOption)
      val program = if (scalaJs) "scivolo-js" else "scivolo-jvm"
      val home = scivoloProgram(scivoloHome.value, scalaVersion.value, program).getParentFile.getParentFile
      val linker = scalaJsVersion(libraryDependencies.value).filter(_ => scalaJs)
      Seq(
        s"--scivolo-home=$home",
        s"--scivolo-stamp=${Stamp.of(home)}",
        "--scivolo-api"
      ) ++ linker.map(v => s"--scivolo-scalajs=$v")
    }
  )

  /** dotty's option compiling for Scala.js, which sbt-scalajs sets. */
  private val ScalaJsOption = "-scalajs"

  /** Determines the Scala.js version of the linker, the one of the `scalajs-library` sbt-scalajs adds. */
  private def scalaJsVersion(dependencies: Seq[ModuleID]): Option[String] =
    dependencies.collectFirst {
      case m if m.organization == "org.scala-js" && m.name.startsWith("scalajs-library") => m.revision
    }

  /**
   * Determines `program` of distribution `home`, refusing Scala versions Scivolo does not compile.
   */
  private def scivoloProgram(home: Option[File], scalaVersion: String, program: String): File = {
    if (!scalaVersion.startsWith(ScalaSeries)) {
      throw new MessageOnlyException(s"Scivolo compiles Scala ${ScalaSeries}x, not $scalaVersion")
    }
    val dir = home.getOrElse(
      throw new MessageOnlyException("No Scivolo distribution: set scivoloHome or SCIVOLO_HOME")
    )
    val file = dir.getAbsoluteFile / "bin" / program
    if (!file.isFile) {
      throw new MessageOnlyException(s"No Scivolo distribution at $dir: $file is missing")
    }
    file
  }
}
