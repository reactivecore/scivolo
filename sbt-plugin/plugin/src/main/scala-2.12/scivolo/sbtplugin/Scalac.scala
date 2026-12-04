package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import sbt.internal.inc.ZincUtil

/** The sbt 1 form of the settings that make Zinc run Scivolo. */
private[sbtplugin] object Scalac {

  /** Makes Zinc compile the Scala sources of `config` through `bridge`, with `options` added. */
  def settings(config: Configuration, bridge: TaskKey[File], options: Def.Initialize[Task[Seq[String]]]): Seq[Setting[?]] =
    Seq(
      config / compile / compilers := {
        val scalac = ZincUtil.scalaCompiler(scalaInstance.value, bridge.value, classpathOptions.value)
        (config / compile / compilers).value.withScalac(scalac)
      },
      config / compile / scalacOptions ++= options.value
    )
}
