package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import sbt.internal.inc.ZincUtil

/** The sbt 2 form of the settings that make Zinc run Scivolo: neither is cached. */
private[sbtplugin] object Scalac {

  /**
   * Makes Zinc compile the Scala sources of `config` through `bridge`, keeping its compiler without
   * one, with `options` added.
   */
  def settings(
      config: Configuration,
      bridge: Def.Initialize[Task[Option[File]]],
      options: Def.Initialize[Task[Seq[String]]]
  ): Seq[Setting[?]] =
    Seq(
      config / compile / compilers := Def.uncached {
        val previous = (config / compile / compilers).value
        val instance = scalaInstance.value
        val classpath = classpathOptions.value
        bridge.value.fold(previous)(jar => previous.withScalac(ZincUtil.scalaCompiler(instance, jar, classpath)))
      },
      config / compile / scalacOptions := Def.uncached((config / compile / scalacOptions).value ++ options.value)
    )
}
