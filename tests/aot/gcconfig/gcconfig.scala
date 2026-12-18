import scala.scalanative.runtime.GC

object gcconfig {
  def main(args: Array[String]): Unit = {
    println(GC.getInitHeapSize())
    println(GC.getMaxHeapSize())
    val kept = Array.fill(4)(new Array[Byte](4 << 20))
    println(kept.map(_.length).sum)
  }
}
