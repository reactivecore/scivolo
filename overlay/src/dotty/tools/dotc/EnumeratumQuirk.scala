// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/dotty/tools/dotc/core/Contexts.scala
//   compiler/src/dotty/tools/dotc/config/Settings.scala
//   compiler/src/dotty/tools/dotc/config/ScalaSettings.scala
package dotty.tools.dotc

/** The `enumeratum` quirk (ADR 0152): the members of dotty's `Context` that the macro of
 *  enumeratum's value enums calls to ask for `-Yretain-trees`, of dotty's names and signatures,
 *  and no others: `ctx.settings.YretainTrees.valueIn(ctx.settingsState)`.
 */
object EnumeratumQuirk {

  /** The context `QuotesImpl.ctx` gives with the quirk on. */
  def context(): core.Contexts.Context =
    new core.Contexts.Context(scala.quoted.runtime.impl.ReflectOps.one("retainTrees") != 0)
}

package core {
  object Contexts {

    /** The context of a compilation whose `-Yretain-trees` is `retainTrees`. */
    final class Context(retainTrees: Boolean) {
      def settings: config.ScalaSettings = new config.ScalaSettings
      def settingsState: config.Settings.SettingsState = new config.Settings.SettingsState(retainTrees)
    }
  }
}

package config {
  final class ScalaSettings {
    def YretainTrees: Settings.Setting[Boolean] = new Settings.Setting[Boolean]
  }

  object Settings {

    /** The value of `-Yretain-trees`. */
    final class SettingsState(val retainTrees: Boolean)

    /** The setting `-Yretain-trees`. */
    final class Setting[T] {
      def valueIn(state: SettingsState): T = state.retainTrees.asInstanceOf[T]
    }
  }
}
