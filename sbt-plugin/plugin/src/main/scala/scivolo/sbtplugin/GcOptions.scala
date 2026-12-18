package scivolo.sbtplugin

import sbt.{Logger, MessageOnlyException}
import scala.concurrent.duration.*
import scala.scalanative.build.*
import scala.scalanative.build.GarbageCollectorConfig.LogLevel

/**
 * Maps the garbage collector settings of `nativeConfig`, resolved as Scala Native resolves them
 * (`ScivoloGcSettings`), to scivolo-aot's `--gc-*` options: the heap sizes and ratios, which the
 * executable takes as the defaults of their environment variables. The settings its prebuilt
 * runtime has built in are honoured only with the values it has.
 */
private[sbtplugin] object GcOptions {

  /** The values of `timeRatio` and `maxFreeRatio` scivolo-aot's runtime has without options. */
  private val DefaultTimeRatio = 0.05
  private val DefaultMaxFreeRatio = 0.8

  /** The values of the settings scivolo-aot's runtime has built in (`crates/snrt/build.rs`). */
  private val BuiltSyncTimeout = 60.seconds
  private val BuiltSyncWarningInterval = 10.seconds
  private val BuiltLogLevel: LogLevel = LogLevel.Warn

  /**
   * Determines scivolo-aot's options for the collector settings of `config`. Refuses what Scala
   * Native's build refuses, such as a setting Immix does not support, and returns the settings
   * scivolo-aot does not honour in `refused`.
   */
  def of(config: NativeConfig): Mapped = {
    val resolved = ScivoloGcSettings.resolve(config)
    if (resolved.issues.nonEmpty) {
      throw new MessageOnlyException(resolved.issues.map("Garbage collector setting " + _).mkString("\n"))
    }
    val v = resolved.values
    val sizes = Seq("--gc-initial-heap-size" -> v.initialHeapSize, "--gc-max-heap-size" -> v.maxHeapSize)
    val ratios = Seq(
      "--gc-time-ratio" -> v.timeRatio.filter(_ != DefaultTimeRatio),
      "--gc-max-free-ratio" -> v.maxFreeRatio.filter(_ != DefaultMaxFreeRatio)
    )
    val options = sizes.flatMap { case (o, size) => size.toSeq.flatMap(s => Seq(o, s.bytes.toString)) } ++
      ratios.flatMap { case (o, ratio) => ratio.toSeq.flatMap(r => Seq(o, r.toString)) }
    Mapped(options, refused(v))
  }

  /** scivolo-aot's options, and the settings it does not honour. */
  final case class Mapped(options: Seq[String], refused: Seq[String])

  /** Logs Scala Native's warnings about collector settings of the build's environment it ignores. */
  def warn(config: NativeConfig, log: Logger): Unit =
    ScivoloGcSettings.resolve(config).warnings.foreach(w => log.warn(w))

  /** Describes the resolved settings `v` scivolo-aot's runtime does not have. */
  private def refused(v: GarbageCollectorConfig): Seq[String] = Seq(
    v.syncTimeout.exists(_ != BuiltSyncTimeout)                 -> s"garbageCollectorConfig.syncTimeout ${v.syncTimeout.mkString}",
    v.syncWarningInterval.exists(_ != BuiltSyncWarningInterval) -> s"garbageCollectorConfig.syncWarningInterval ${v.syncWarningInterval.mkString}",
    v.logLevel.exists(_ != BuiltLogLevel)                       -> s"garbageCollectorConfig.logLevel ${v.logLevel.mkString}",
    v.logFile.nonEmpty                                          -> "garbageCollectorConfig.logFile",
    v.statsEnabled.contains(true)                               -> "garbageCollectorConfig.statsEnabled",
    v.trapBasedYieldPoints.contains(true)                       -> "garbageCollectorConfig.trapBasedYieldPoints"
  ).collect { case (true, setting) => setting }
}
