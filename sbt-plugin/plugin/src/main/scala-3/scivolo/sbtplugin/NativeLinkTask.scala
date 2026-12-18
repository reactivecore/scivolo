package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import sbt.util.CacheImplicits.given
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*
import xsbti.HashedVirtualFileRef

/**
 * The sbt 2 form of the `nativeLink` scivolo-aot runs: a task cached on the classpath's contents,
 * the command and the distribution, whose executable sbt keeps as its output.
 */
private[sbtplugin] object NativeLinkTask {

  /** Makes scivolo-aot link `config` where `linked` holds, keeping Scala Native's link elsewhere. */
  def settings(config: Configuration, linked: Def.Initialize[Boolean]): Seq[Setting[?]] = {
    val classpath = Def.task {
      val converter = fileConverter.value
      (config / fullClasspath).value.map(entry => converter.toPath(entry.data).toFile)
    }
    val command = ScivoloNativePlugin.command(config, classpath)
    val link = Def
      .cachedTask {
        val _ = ((config / fullClasspath).value, ScivoloNativePlugin.distribution.value)
        val args = command.value
        val executable = fileConverter.value.toVirtualFile(Link.run(args, streams.value.log).toPath)
        Def.declareOutput(executable)
        executable: HashedVirtualFileRef
      }
      .tag(NativeTags.Link)
    Seq(
      config / nativeLink := Def.uncached(Def.taskIf {
        if (linked.value) link.value else (config / nativeLink).value
      }.value)
    )
  }
}
