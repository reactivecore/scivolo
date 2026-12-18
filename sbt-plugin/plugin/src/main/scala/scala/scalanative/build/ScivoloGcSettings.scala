package scala.scalanative.build

/** Resolves the garbage collector settings of a `NativeConfig` as Scala Native's build does. */
object ScivoloGcSettings {

  /** The values of all settings, with the problems that fail Scala Native's build and its warnings. */
  final case class Resolved(values: GarbageCollectorConfig, issues: Seq[String], warnings: Seq[String])

  /**
   * Determines the settings of `config` as Scala Native builds them into the program: each from
   * `config.garbageCollectorConfig`, else the build's environment variable, else a legacy `-D`
   * compile option, else its default (`GarbageCollectorConfig.Settings.resolve`).
   */
  def resolve(config: NativeConfig): Resolved = {
    val resolved = GarbageCollectorConfig.Settings.resolve(config)
    Resolved(resolved.values, resolved.issues, resolved.warnings)
  }
}
