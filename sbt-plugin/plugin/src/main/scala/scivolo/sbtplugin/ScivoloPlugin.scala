package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*

/**
 * Compiles the main and test Scala sources of every Scala 3.9 project with Scivolo's scivolo-jvm
 * instead of dotty, or with scivolo-js where sbt-scalajs compiles for Scala.js (dotty's `-scalajs`);
 * projects on other Scala versions, with a compiler plugin, and those with
 * `disablePlugins(ScivoloPlugin)` keep their own compiler. `ScivoloNativePlugin` compiles Scala
 * Native projects with scivolo-aot, without Scala Native's compiler plugin, and links them.
 * Zinc runs Scivolo through its own compiler bridge on the sources it invalidates, which reports
 * the classes' API hashes, dependencies and used names for Zinc's incremental compilation; the
 * option `--scivolo-stamp` changes with the distribution, and a changed option makes Zinc compile
 * all sources anew.
 */
object ScivoloPlugin extends AutoPlugin {
  override def requires = plugins.JvmPlugin
  override def trigger = allRequirements

  object autoImport {
    val scivoloHome = settingKey[Option[File]](
      "The Scivolo distribution that compiles the main and test sources (default: the environment's SCIVOLO_HOME)"
    )
    val scivoloThreads = settingKey[Int](
      "The number of threads of a Scivolo compile, at least 1; its output is the same for any number (default: 4)"
    )
    val scivoloProcesses = settingKey[Int](
      "Experimental: the number of processes of a Scivolo compile, at least 1, each writing the classes of a group of the sources; with more than one, TASTy UUIDs and Zinc name hashes depend on the groups; a Scala Native compile is one process (default: 1)"
    )
    @transient
    val scivoloBridge = taskKey[File]("The compiler bridge jar through which Zinc runs Scivolo")
  }
  import autoImport.*

  /** The Scala versions Scivolo compiles. */
  private[sbtplugin] val ScalaSeries = "3.9."

  /** The number of threads of a compile where `scivoloThreads` is not set. */
  private val DefaultThreads = 4

  override def buildSettings: Seq[Setting[?]] = Seq(
    scivoloHome := sys.env.get("SCIVOLO_HOME").map(file),
    scivoloThreads := DefaultThreads,
    scivoloProcesses := 1
  )

  override def projectSettings: Seq[Setting[?]] =
    (scivoloBridge := Bridge.retrieve(dependencyResolution.value, target.value, streams.value.log)) +:
      (compiledByScivolo(Compile) ++ compiledByScivolo(Test))

  /**
   * Makes Scivolo compile the Scala sources of `config` where `isCompiledByScivolo` holds, its classes
   * going to Zinc with their API; elsewhere, neither the bridge nor the distribution is looked up.
   */
  private def compiledByScivolo(config: Configuration): Seq[Setting[?]] = {
    val bridge = Def.taskIf {
      if (isCompiledByScivolo.value) Some(scivoloBridge.value) else None
    }
    val options = Def.task {
      val scalaJs = (config / scalacOptions).value.contains(ScalaJsOption)
      val home = scivoloHome.value
      val threads = scivoloThreads.value
      val processes = scivoloProcesses.value
      if (!isCompiledByScivolo.value) Nil
      else {
        val program = if (scalaJs) "scivolo-js" else "scivolo-jvm"
        val dist = scivoloProgram(home, program).getParentFile.getParentFile
        if (threads < 1) throw new MessageOnlyException(s"scivoloThreads is $threads, not at least 1")
        if (processes < 1) throw new MessageOnlyException(s"scivoloProcesses is $processes, not at least 1")
        Seq(
          s"--scivolo-home=$dist",
          s"--scivolo-stamp=${Stamp.of(Seq(dist))}",
          s"--scivolo-threads=$threads",
          s"--scivolo-processes=$processes",
          "--scivolo-api"
        )
      }
    }
    Scalac.settings(config, bridge, options)
  }

  /**
   * Determines whether Scivolo compiles a project: one on Scala 3.9 without a compiler plugin
   * (`addCompilerPlugin`, Scala Native's JUnit plugin), which Scivolo does not run, other than
   * Scala Native's own, which `ScivoloNativePlugin` leaves out then.
   */
  private[sbtplugin] val isCompiledByScivolo = Def.setting {
    scalaVersion.value.startsWith(ScalaSeries) &&
    !libraryDependencies.value.exists(m => isCompilerPlugin(m) && !isNscPlugin(m))
  }

  /** Determines whether `module` is Scala Native's compiler plugin, as sbt-scala-native adds it. */
  private[sbtplugin] def isNscPlugin(module: ModuleID): Boolean =
    module.organization == "org.scala-native" && module.name == "nscplugin"

  /**
   * The configurations of compiler plugin dependencies: sbt's `plugin` and the one of
   * sbt-scala-native's JUnit plugin.
   */
  private val PluginConfigurations = Set(Configurations.CompilerPlugin.name, "scala-native-test-plugin")

  /** Determines whether `module` is a compiler plugin, a dependency in a `PluginConfigurations`. */
  private[sbtplugin] def isCompilerPlugin(module: ModuleID): Boolean =
    module.configurations.exists(c => PluginConfigurations(c.split("->").head))

  /** dotty's option compiling for Scala.js, which sbt-scalajs sets. */
  private val ScalaJsOption = "-scalajs"

  /** Determines `program` of distribution `home`, refusing a missing distribution. */
  private[sbtplugin] def scivoloProgram(home: Option[File], program: String): File = {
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
