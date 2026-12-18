package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import sbt.util.CacheImplicits.given
import scala.scalanative.sbtplugin.ScalaNativePlugin.autoImport.*
import xsbti.HashedVirtualFileRef

/**
 * The sbt 2 form of the link tasks scivolo-aot runs: tasks cached on the classpath's contents, the
 * command and the distribution, whose executable sbt keeps as their output.
 */
private[sbtplugin] object NativeLinkTask {

  /**
   * Makes scivolo-aot run `nativeLink`, `nativeLinkReleaseFast` and `nativeLinkReleaseFull` of
   * `config` where `linked` holds, keeping Scala Native's links elsewhere.
   */
  def settings(config: Configuration, linked: Def.Initialize[Boolean]): Seq[Setting[?]] = Seq(
    nativeLink -> "",
    nativeLinkReleaseFast -> ScivoloNativePlugin.ReleaseFastSuffix,
    nativeLinkReleaseFull -> ScivoloNativePlugin.ReleaseFullSuffix
  ).map { (key, suffix) =>
    val command = ScivoloNativePlugin.command(config, key, suffix, Scalac.files(config / fullClasspath))
    val link = Def
      .cachedTask {
        val _ = ((config / fullClasspath).value, ScivoloNativePlugin.distribution.value)
        val args = command.value
        val executable = fileConverter.value.toVirtualFile(Link.run(args, streams.value.log).toPath)
        Def.declareOutput(executable)
        executable: HashedVirtualFileRef
      }
      .tag(NativeTags.Link)
    config / key := Def.uncached(Def.taskIf {
      if (linked.value) link.value else (config / key).value
    }.value)
  }
}
