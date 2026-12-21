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
 * Links the executables of every Scala 3.9 project of sbt-scala-native with scivolo-aot instead of
 * Scala Native's linker: `nativeLink`, `nativeLinkReleaseFast` and `nativeLinkReleaseFull` of
 * `Compile` and `Test` (main class Scala Native's `TestMain`), into the files Scala Native links,
 * skipped when nothing changed (ADR 0161). `disablePlugins(ScivoloPlugin)` keeps Scala Native's
 * compiler plugin and linker.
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

  /** Determines whether `option` is one of Scala Native's compiler plugin that changes only positions. */
  private def isPositionOption(option: String): Boolean =
    Seq("-P:scalanative:positionRelativizationPaths:", "-P:scalanative:mapSourceURI:").exists(option.startsWith)

  /**
   * Leaves Scala Native's compiler plugin out of the dependencies sbt resolves for a project
   * Scivolo compiles.
   */
  private val withoutCompilerPlugin = Scalac.withoutDependencies(Def.setting {
    val compiled = ScivoloPlugin.isCompiledByScivolo.value
    (module: ModuleID) => compiled && ScivoloPlugin.isNscPlugin(module)
  })

  /**
   * Determines the change to the compiler options of `config` where Scivolo compiles the project:
   * Scala Native's plugin options that change only positions removed (the bridge drops those added
   * later and refuses the others), `NativeOption` and a `ProvidedOption` for each runtime library of
   * the class path added. Refuses a Java source and a runtime library of another Scala Native
   * version.
   */
  private def compileOptions(config: Configuration): Def.Initialize[Task[Seq[String] => Seq[String]]] = {
    val classpath = Scalac.files(config / externalDependencyClasspath)
    Def.taskIf {
      if (ScivoloPlugin.isCompiledByScivolo.value) {
        (config / sources).value.map(_.toString).find(_.endsWith(".java")).foreach { source =>
          throw new MessageOnlyException(s"Scivolo does not compile Java sources of a Scala Native project: $source")
        }
        val provided = classpath.value.filter(Link.isRuntimeLibrary).map(ProvidedOption + _.getAbsolutePath)
        (options: Seq[String]) => options.filterNot(isPositionOption) ++ (NativeOption +: provided)
      } else (options: Seq[String]) => options
    }
  }

  /** The suffixes sbt-scala-native adds to the module name in the executables of its release links. */
  private[sbtplugin] val ReleaseFastSuffix = "-release-fast"
  private[sbtplugin] val ReleaseFullSuffix = "-release-full"

  /**
   * Determines the command with which `link` (`nativeLink`, `nativeLinkReleaseFast` or
   * `nativeLinkReleaseFull`) of `config` links, with its `nativeConfig`, from the files of
   * `classpath` (`Link.command`) into the executable of the module name with `suffix`, logging how
   * it differs from Scala Native's link (`NativeOptions.report`).
   */
  private[sbtplugin] def command(
      config: Configuration,
      link: TaskKey[?],
      suffix: String,
      classpath: Def.Initialize[Task[Seq[File]]]
  ): Def.Initialize[Task[Seq[String]]] =
    Def.task {
      val native = (config / link / nativeConfig).value
      NativeOptions.report(native, streams.value.log)
      val test = config.name == Test.name
      val module = (config / moduleName).value + suffix
      Link.command(
        Link.Input(
          aot = aot.value,
          classpath = classpath.value,
          main = (config / selectMainClass).value,
          config = native,
          output = Link.output((config / crossTarget).value, module, native, test)
        )
      )
    }

  private val aot = Def.task(ScivoloPlugin.scivoloProgram(scivoloDistribution.value, "scivolo-aot"))

  /** Determines a hash of the distribution, which changes with its scivolo-aot. */
  private[sbtplugin] val distribution: Def.Initialize[Task[String]] =
    Def.task(Stamp.of(Seq(aot.value.getParentFile.getParentFile)))
}
