import scala.sys.process._
import scala.util.Try

import sbt._

/** Determines the plugin's version: the workspace version of `Cargo.toml`, followed by
  * `-SNAPSHOT` unless the checkout's commit is tagged `v<version>`.
  */
object ScivoloVersion {
  private val WorkspaceVersion = """(?s).*\[workspace\.package\][^\[]*?\nversion = "([^"]+)".*""".r

  def apply(cargoToml: File): String = {
    val version = IO.read(cargoToml) match {
      case WorkspaceVersion(v) => v
      case _                   => sys.error(s"no workspace version in $cargoToml")
    }
    val tag   = s"v$version"
    val onTag = Try(Seq("git", "tag", "--points-at", "HEAD", "--list", tag).!!.trim == tag).getOrElse(false)
    if (onTag) version else s"$version-SNAPSHOT"
  }
}
