package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import scala.scalanative.sbtplugin.ScalaNativePlugin
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*
import scivolo.sbtplugin.ScivoloPlugin.autoImport.*

/**
 * Links the executables of `run` and `test` of every Scala 3.9 project of sbt-scala-native with the
 * distribution's scivolo-aot instead of Scala Native's linker: `Compile / nativeLink` and
 * `Test / nativeLink` (main class Scala Native's `TestMain`), into the files Scala Native links,
 * skipped when nothing changed (ADR 0161). `disablePlugins(ScivoloPlugin)` keeps Scala Native's
 * linker; `nativeLinkReleaseFast` and `nativeLinkReleaseFull` stay Scala Native's.
 */
object ScivoloNativePlugin extends AutoPlugin {
  override def requires = ScalaNativePlugin && ScivoloPlugin
  override def trigger = allRequirements

  override def projectSettings: Seq[Setting[?]] =
    NativeLinkTask.settings(Compile, isLinkedByScivolo) ++ NativeLinkTask.settings(Test, isLinkedByScivolo)

  /** Determines whether scivolo-aot links a project: one on Scala 3.9. */
  private val isLinkedByScivolo = Def.setting(scalaVersion.value.startsWith(ScivoloPlugin.ScalaSeries))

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
