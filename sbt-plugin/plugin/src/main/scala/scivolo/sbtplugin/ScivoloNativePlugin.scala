package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import scala.scalanative.sbtplugin.ScalaNativePlugin
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*
import scivolo.sbtplugin.ScivoloPlugin.autoImport.*

/**
 * Compiles every Scala 3.9 project of sbt-scala-native that `ScivoloPlugin` compiles with the
 * distribution's scivolo-aot, into NIR and TASTy files, without Scala Native's compiler plugin and
 * its options; a project with another compiler plugin keeps dotty and Scala Native's plugin.
 * Links the executables of `run` and `test` of every Scala 3.9 project of sbt-scala-native with
 * scivolo-aot instead of Scala Native's linker: `Compile / nativeLink` and `Test / nativeLink`
 * (main class Scala Native's `TestMain`), into the files Scala Native links, skipped when nothing
 * changed (ADR 0161). `disablePlugins(ScivoloPlugin)` keeps Scala Native's compiler plugin and
 * linker; `nativeLinkReleaseFast` and `nativeLinkReleaseFull` stay Scala Native's.
 */
object ScivoloNativePlugin extends AutoPlugin {
  override def requires = ScalaNativePlugin && ScivoloPlugin
  override def trigger = allRequirements

  override def projectSettings: Seq[Setting[?]] =
    withoutCompilerPlugin +: Seq(Compile, Test).flatMap { config =>
      NativeLinkTask.settings(config, isLinkedByScivolo) :+ Scalac.edited(config, compileOptions(config))
    }

  /** Determines whether scivolo-aot links a project: one on Scala 3.9. */
  private val isLinkedByScivolo = Def.setting(scalaVersion.value.startsWith(ScivoloPlugin.ScalaSeries))

  /** The option that makes the bridge compile with scivolo-aot. */
  private val NativeOption = "--scivolo-native"

  /** The option naming a class path entry scivolo-aot brings itself, which the bridge leaves out. */
  private val ProvidedOption = "--scivolo-provided="

  /** The prefix of the options of Scala Native's compiler plugin. */
  private val PluginOptionPrefix = "-P:scalanative:"

  /** Scala Native's compiler plugin, as sbt-scala-native adds it. */
  private def isNscPlugin(module: ModuleID): Boolean =
    module.organization == "org.scala-native" && module.name == "nscplugin"

  /**
   * Removes Scala Native's compiler plugin from a Scala 3.9 project without another compiler
   * plugin, which Scivolo compiles then.
   */
  private val withoutCompilerPlugin = libraryDependencies := {
    val all = libraryDependencies.value
    val others = all.filterNot(isNscPlugin)
    val scala39 = scalaVersion.value.startsWith(ScivoloPlugin.ScalaSeries)
    if (scala39 && !others.exists(ScivoloPlugin.isCompilerPlugin)) others else all
  }

  /**
   * Determines the change to the compiler options of `config` where Scivolo compiles the project:
   * Scala Native's plugin options removed, `NativeOption` and a `ProvidedOption` for each runtime
   * library of the class path added. Refuses a Java source and a runtime library of another Scala
   * Native version.
   */
  private def compileOptions(config: Configuration): Def.Initialize[Task[Seq[String] => Seq[String]]] = {
    val classpath = Scalac.files(config / dependencyClasspath)
    Def.taskIf {
      if (ScivoloPlugin.isCompiledByScivolo.value) {
        (config / sources).value.map(_.toString).find(_.endsWith(".java")).foreach { source =>
          throw new MessageOnlyException(s"Scivolo does not compile Java sources of a Scala Native project: $source")
        }
        val provided = classpath.value.filter(Link.isRuntimeLibrary).map(ProvidedOption + _.getAbsolutePath)
        (options: Seq[String]) => options.filterNot(_.startsWith(PluginOptionPrefix)) ++ (NativeOption +: provided)
      } else (options: Seq[String]) => options
    }
  }

  /** Determines the command that links `config` from the files of `classpath` (`Link.command`). */
  private[sbtplugin] def command(
      config: Configuration,
      classpath: Def.Initialize[Task[Seq[File]]]
  ): Def.Initialize[Task[Seq[String]]] =
    Def.task {
      val native = (config / nativeLink / nativeConfig).value
      val test = config.name == Test.name
      Link.command(
        Link.Input(
          aot = aot.value,
          classpath = classpath.value,
          main = (config / selectMainClass).value,
          config = native,
          output = Link.output((config / crossTarget).value, (config / moduleName).value, native, test)
        )
      )
    }

  private val aot = Def.task(ScivoloPlugin.scivoloProgram(scivoloHome.value, "scivolo-aot"))

  /** Determines a hash of the distribution, which changes with its scivolo-aot. */
  private[sbtplugin] val distribution: Def.Initialize[Task[String]] =
    Def.task(Stamp.of(Seq(aot.value.getParentFile.getParentFile)))
}
