package scivolo.sbtplugin

import sbt._
import sbt.librarymanagement.DependencyResolution

/** Fetches Scivolo's compiler bridge, published with the plugin's version. */
private[sbtplugin] object Bridge {
  private val Module = "net.reactivecore" % "scivolo-sbt-bridge" % Version.value

  /** Retrieves the bridge jar into `target`, once for a released version, on every call for a snapshot. */
  def retrieve(resolution: DependencyResolution, target: File, log: Logger): File = {
    val dir = target / "scivolo-bridge" / Version.value
    val retrieved = target / "scivolo-bridge" / s"bridge-${Version.value}.jar"
    if (retrieved.isFile && !Version.value.endsWith("-SNAPSHOT")) return retrieved
    resolution.retrieve(Module.intransitive(), None, dir, log) match {
      case Right(files) =>
        val jar = files.find(_.getName.endsWith(".jar")).getOrElse(throw new MessageOnlyException(s"$Module has no jar"))
        IO.copyFile(jar, retrieved)
        retrieved
      case Left(warning) => throw warning.resolveException
    }
  }
}
