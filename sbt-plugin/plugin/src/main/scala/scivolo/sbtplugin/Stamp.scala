package scivolo.sbtplugin

import java.io.File
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.security.MessageDigest

/** A hash of files that changes when one of them does. */
private[sbtplugin] object Stamp {

  /**
   * Hashes the path, size and modification time of `stated` and of the files in the directories
   * among them, and the path and contents of `read`.
   */
  def of(stated: Seq[File], read: Seq[File]): String = {
    val digest = MessageDigest.getInstance("SHA-256")
    def add(text: String): Unit = digest.update(text.getBytes(StandardCharsets.UTF_8))
    for (f <- stated.flatMap(expand)) {
      add(s"${f.getAbsolutePath}\u0000${f.length}\u0000${f.lastModified}\n")
    }
    for (f <- read) {
      add(s"${f.getAbsolutePath}\u0000")
      if (f.isFile) digest.update(Files.readAllBytes(f.toPath))
      add("\n")
    }
    digest.digest().map(b => f"$b%02x").mkString
  }

  private def expand(f: File): Seq[File] =
    if (f.isDirectory) Option(f.listFiles).toSeq.flatten.sortBy(_.getName).flatMap(expand)
    else if (f.isFile) Seq(f)
    else Seq.empty
}
