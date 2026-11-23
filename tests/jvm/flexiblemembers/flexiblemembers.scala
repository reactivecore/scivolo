//> using options -Yexplicit-nulls
import java.util.zip.ZipEntry
import scala.jdk.CollectionConverters.*

object flexiblemembers {
  def names(entries: java.util.Enumeration[? <: ZipEntry]): List[String] = {
    var out = List.empty[String]
    while (entries.hasMoreElements) {
      val e = entries.nextElement
      out = e.getName :: out
    }
    out.reverse
  }

  def main(args: Array[String]): Unit = {
    val list = java.util.Arrays.asList(new ZipEntry("a.txt"), new ZipEntry("b/c.txt"))
    println(names(java.util.Collections.enumeration(list)))
  }
}
