package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*

/** The sbt 1 form of the `nativeLink` scivolo-aot runs: the executable, skipped by its stamp when unchanged. */
private[sbtplugin] object NativeLinkTask {

  /** Makes scivolo-aot link `config` where `linked` holds, keeping Scala Native's link elsewhere. */
  def settings(config: Configuration, linked: Def.Initialize[Boolean]): Seq[Setting[?]] = {
    val classpath = Def.task((config / fullClasspath).value.map(_.data))
    val command = ScivoloNativePlugin.command(config, classpath)
    val link = Def.task(Link.runUnlessUnchanged(command.value, streams.value.log)).tag(NativeTags.Link)
    Seq(
      config / nativeLink := Def.taskIf {
        if (linked.value) link.value else (config / nativeLink).value
      }.value
    )
  }
}
