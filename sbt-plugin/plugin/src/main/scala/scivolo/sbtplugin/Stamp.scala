package scivolo.sbtplugin

import java.io.File
import java.nio.charset.StandardCharsets
import java.security.MessageDigest

/** A hash of files that changes when one of them does. */
private[sbtplugin] object Stamp {

  /** Hashes the path, size and modification time of `files` and of the files in the directories among them. */
  def of(files: Seq[File]): String = {
    val digest = MessageDigest.getInstance("SHA-256")
    for (f <- files.flatMap(expand)) {
      val entry = s"${f.getAbsolutePath}\u0000${f.length}\u0000${f.lastModified}\n"
      digest.update(entry.getBytes(StandardCharsets.UTF_8))
    }
    digest.digest().map(b => f"$b%02x").mkString
  }

  private def expand(f: File): Seq[File] =
    if (f.isDirectory) Option(f.listFiles).toSeq.flatten.sortBy(_.getName).flatMap(expand)
    else if (f.isFile) Seq(f)
    else Seq.empty
}
