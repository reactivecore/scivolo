import scala.scalanative.runtime.Intrinsics.{castIntToRawSizeUnsigned, unsignedOf}
import scala.scalanative.unsafe._
import scala.scalanative.unsigned._

/** The sizes `stackalloc` allocates for computed arguments: two neighbouring allocations are at
 *  least the size of one apart.
 */
object stackallocsizes {
  def apart(a: Ptr[Byte], b: Ptr[Byte]): Long = math.abs(a.toLong - b.toLong)
  def twice(n: CSize): CSize = n + n

  def intrinsic(size: CSize): Long =
    apart(stackalloc[Byte](size * unsignedOf(castIntToRawSizeUnsigned(2))),
      stackalloc[Byte](size * unsignedOf(castIntToRawSizeUnsigned(2))))
  def product(size: CSize): Long =
    apart(stackalloc[Byte](size * 2.toUSize), stackalloc[Byte](size * 2.toUSize))
  def sum(size: CSize): Long =
    apart(stackalloc[Byte](size + 32.toUSize), stackalloc[Byte](size + 32.toUSize))
  def call(): Long = apart(stackalloc[Byte](twice(32.toUSize)), stackalloc[Byte](twice(32.toUSize)))
  def longs(count: CSize): Long =
    apart(stackalloc[Byte](count * sizeof[Long]), stackalloc[Byte](count * sizeof[Long]))
  def ubyte(n: UByte): Long = apart(stackalloc[Byte](n), stackalloc[Byte](n))
  def toUByte(n: Int): Long = apart(stackalloc[Byte](n.toUByte), stackalloc[Byte](n.toUByte))
  def toUShort(n: Int): Long = apart(stackalloc[Byte](n.toUShort), stackalloc[Byte](n.toUShort))
  def converted(n: Int): Long = apart(stackalloc[Byte](n.toUSize), stackalloc[Byte](n.toUSize))

  def main(args: Array[String]): Unit = {
    val n = 32 + args.length
    val size = n.toUSize
    println(s"size * unsignedOf(..): ${intrinsic(size) >= 64}")
    println(s"size * 2.toUSize: ${product(size)  >= 64}")
    println(s"size + 32.toUSize: ${sum(size) >= 64}")
    println(s"twice(32.toUSize): ${call() >= 64}")
    println(s"count * sizeof[Long]: ${longs(size) >= 256}")
    println(s"200.toUByte: ${val d = ubyte((n + 168).toUByte); d >= 200 && d < 1000}")
    println(s"n.toUByte: ${val d = toUByte(n + 168); d >= 200 && d < 1000}")
    println(s"n.toUShort: ${val d = toUShort(n + 39968); d >= 40000 && d < 50000}")
    println(s"n.toUSize: ${converted(n * 2) >= 64}")
  }
}
