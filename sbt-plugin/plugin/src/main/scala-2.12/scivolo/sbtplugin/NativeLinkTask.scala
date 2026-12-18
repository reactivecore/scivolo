package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*

/** The sbt 1 form of the link tasks scivolo-aot runs: the executable, skipped by its stamp when unchanged. */
private[sbtplugin] object NativeLinkTask {

  /**
   * Makes scivolo-aot run `nativeLink`, `nativeLinkReleaseFast` and `nativeLinkReleaseFull` of
   * `config` where `linked` holds, keeping Scala Native's links elsewhere.
   */
  def settings(config: Configuration, linked: Def.Initialize[Boolean]): Seq[Setting[?]] = Seq(
    nativeLink -> "",
    nativeLinkReleaseFast -> ScivoloNativePlugin.ReleaseFastSuffix,
    nativeLinkReleaseFull -> ScivoloNativePlugin.ReleaseFullSuffix
  ).map { case (key, suffix) =>
    val command = ScivoloNativePlugin.command(config, key, suffix, Scalac.files(config / fullClasspath))
    val link = Def.task(Link.runUnlessUnchanged(command.value, streams.value.log)).tag(NativeTags.Link)
    config / key := Def.taskIf {
      if (linked.value) link.value else (config / key).value
    }.value
  }
}
