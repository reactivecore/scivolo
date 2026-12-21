package scivolo.sbtplugin

import java.io.{FileNotFoundException, IOException}
import java.net.URI
import java.nio.file.{Files, StandardCopyOption}

import scala.sys.process.*

import sbt.*

/** Fetches a released Scivolo distribution from its GitHub release into the user's cache. */
private[sbtplugin] object Distribution {
  private val Releases = "https://github.com/reactivecore/scivolo/releases/download"

  /**
   * Determines the distribution of `version` for this machine: `dist/scivolo-<version>-<target>` in
   * Scivolo's cache directory, downloaded and unpacked if missing. Refuses a version without a
   * release for this machine and a machine without distributions.
   */
  def retrieve(version: String, log: Logger): File = synchronized {
    val name = s"scivolo-$version-$target"
    val dir = cacheDir / "dist" / name
    if (!isUnpacked(dir)) download(version, name, dir, log)
    dir
  }

  private def isUnpacked(dir: File): Boolean = (dir / "bin").isDirectory

  /**
   * Downloads and unpacks the archive `name` of release `version` into `dir`, through a directory
   * beside it that is moved into place, so another sbt sees either nothing or all of it.
   */
  private def download(version: String, name: String, dir: File, log: Logger): Unit = {
    val url = s"$Releases/v$version/$name.tar.gz"
    IO.createDirectory(dir.getParentFile)
    val tmp = Files.createTempDirectory(dir.getParentFile.toPath, s"$name-").toFile
    try {
      val archive = tmp / s"$name.tar.gz"
      log.info(s"Downloading Scivolo $version from $url")
      try {
        val in = new URI(url).toURL.openStream()
        try Files.copy(in, archive.toPath)
        finally in.close()
      } catch {
        case e: IOException =>
          val reason = e match {
            case _: FileNotFoundException => "not found"
            case _                        => e.toString
          }
          throw new MessageOnlyException(
            s"No Scivolo $version for $target at $url ($reason): set scivoloVersion to a released version, or scivoloHome"
          )
      }
      val code = Process(Seq("tar", "-xzf", archive.getPath, "-C", tmp.getPath)).!(log)
      if (code != 0) throw new MessageOnlyException(s"Unpacking $archive failed with exit code $code")
      try Files.move((tmp / name).toPath, dir.toPath, StandardCopyOption.ATOMIC_MOVE)
      catch { case _: IOException if isUnpacked(dir) => () }
    } finally IO.delete(tmp)
  }

  /**
   * Determines Scivolo's cache directory, as its programs do: `SCIVOLO_CACHE`, else `scivolo` in
   * the user's cache directory (`XDG_CACHE_HOME`, `~/Library/Caches` on macOS, else `~/.cache`).
   */
  private def cacheDir: File = {
    val home = file(sys.props("user.home"))
    sys.env.get("SCIVOLO_CACHE").map(file).getOrElse {
      sys.env.get("XDG_CACHE_HOME") match {
        case Some(xdg)     => file(xdg) / "scivolo"
        case None if isMac => home / "Library" / "Caches" / "scivolo"
        case None          => home / ".cache" / "scivolo"
      }
    }
  }

  private def isMac: Boolean = sys.props("os.name").startsWith("Mac")

  /** Determines the target of this machine as the distribution archives name it (`macos-arm64`, …). */
  private def target: String = {
    val os =
      if (isMac) "macos"
      else if (sys.props("os.name") == "Linux") "linux"
      else throw new MessageOnlyException(s"No Scivolo distribution for ${sys.props("os.name")}: set scivoloHome")
    val arch = sys.props("os.arch") match {
      case "amd64" | "x86_64"  => "x86_64"
      case "aarch64" | "arm64" => "arm64"
      case other               => throw new MessageOnlyException(s"No Scivolo distribution for $other: set scivoloHome")
    }
    s"$os-$arch"
  }
}
