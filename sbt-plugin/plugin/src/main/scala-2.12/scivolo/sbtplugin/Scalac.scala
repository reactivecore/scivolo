package scivolo.sbtplugin

import sbt.*
import sbt.Keys.*
import sbt.internal.inc.ZincUtil

/** The sbt 1 form of the settings that make Zinc run Scivolo. */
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
      config / compile / compilers := {
        val previous = (config / compile / compilers).value
        val instance = scalaInstance.value
        val classpath = classpathOptions.value
        bridge.value.fold(previous)(jar => previous.withScalac(ZincUtil.scalaCompiler(instance, jar, classpath)))
      },
      config / compile / scalacOptions ++= options.value
    )

  /** Changes the compiler options of `config`'s compile with `edit`. */
  def edited(config: Configuration, edit: Def.Initialize[Task[Seq[String] => Seq[String]]]): Setting[?] =
    config / compile / scalacOptions := edit.value((config / compile / scalacOptions).value)

  /** Leaves the modules `left` determines out of the dependencies sbt resolves. */
  def withoutDependencies(left: Def.Initialize[ModuleID => Boolean]): Setting[?] =
    allDependencies := allDependencies.value.filterNot(left.value)

  /** Determines the files of `classpath`. */
  def files(classpath: Def.Initialize[Task[Classpath]]): Def.Initialize[Task[Seq[File]]] =
    Def.task(classpath.value.map(_.data))
}
