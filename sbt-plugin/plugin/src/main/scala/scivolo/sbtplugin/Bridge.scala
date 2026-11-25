package scivolo.sbtplugin

import sbt._
import sbt.librarymanagement.DependencyResolution

/** Fetches Scivolo's compiler bridge, published with the plugin's version. */
private[sbtplugin] object Bridge {
  private val Module = "net.reactivecore" % "scivolo-sbt-bridge" % Version.value

  /** Retrieves the bridge jar into `target`. */
  def retrieve(resolution: DependencyResolution, target: File, log: Logger): File = {
    val dir = target / "scivolo-bridge"
    resolution.retrieve(Module.intransitive(), None, dir, log) match {
      case Right(files) =>
        files
          .find(_.getName.endsWith(".jar"))
          .getOrElse(throw new MessageOnlyException(s"$Module has no jar"))
      case Left(warning) => throw warning.resolveException
    }
  }
}
