package scivolo.sbtplugin

import sbt.MessageOnlyException
import scala.scalanative.build.*

/**
 * Maps sbt-scala-native's `nativeConfig` to scivolo-aot's options: the linking options and
 * single-threading. Settings that change only how Scala Native's own toolchain works (clang and its
 * compile options, the optimizer, `check`, `dump`, incremental compilation) are left out, as is
 * `embedResources`: scivolo-aot embeds every resource of the classpath. The others are refused
 * where they are not Scala Native's default.
 */
private[sbtplugin] object NativeOptions {

  /** Determines scivolo-aot's options for `config`, refusing the settings it does not honour. */
  def of(config: NativeConfig): Seq[String] = {
    val refused = unsupported(config)
    if (refused.nonEmpty) {
      throw new MessageOnlyException(
        refused.mkString("Scivolo's link does not support these nativeConfig settings: ", ", ", "; ") +
          "use Scala Native's defaults or disablePlugins(ScivoloPlugin)"
      )
    }
    config.linkingOptions.flatMap(o => Seq("--native-linking", o)) ++
      (if (config.multithreading.contains(false)) Seq("--no-multithreading") else Nil)
  }

  /** Describes the settings of `config` scivolo-aot does not honour that differ from the default. */
  private def unsupported(c: NativeConfig): Seq[String] = Seq(
    (c.gc != GC.default)                         -> s"gc ${c.gc}",
    (c.mode != Mode.default)                     -> s"mode ${c.mode}",
    (c.lto != LTO.default)                       -> s"lto ${c.lto}",
    (c.buildTarget != BuildTarget.default)       -> s"buildTarget ${c.buildTarget}",
    c.targetTriple.nonEmpty                      -> s"targetTriple ${c.targetTriple.mkString}",
    c.sanitizer.nonEmpty                         -> s"sanitizer ${c.sanitizer.mkString}",
    c.linkStubs                                  -> "linkStubs",
    c.linktimeProperties.nonEmpty                -> "linktimeProperties",
    c.serviceProviders.nonEmpty                  -> "serviceProviders",
    (c.resourceIncludePatterns != NativeConfig.empty.resourceIncludePatterns) -> "resourceIncludePatterns",
    c.resourceExcludePatterns.nonEmpty           -> "resourceExcludePatterns",
    c.sourceLevelDebuggingConfig.enabled         -> "sourceLevelDebuggingConfig",
    (c.semanticsConfig != SemanticsConfig.default) -> "semanticsConfig",
    (c.garbageCollectorConfig != GarbageCollectorConfig.default) -> "garbageCollectorConfig"
  ).collect { case (true, setting) => setting }
}
