import scala.scalanative.runtime.{Intrinsics, fromRawPtr}
import scala.scalanative.runtime.Intrinsics.{castIntToRawSize, castIntToRawSizeUnsigned, castRawSizeToInt, unsignedOf}
import scala.scalanative.unsafe._
import scala.scalanative.unsigned._

/** The sizes `stackalloc` allocates for computed arguments: two neighbouring allocations are at
 *  least the size of one apart and less than twice that, the sizes being far above what the memory
 *  of one needs besides.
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
    apart(stackalloc[Byte](size + 1024.toUSize), stackalloc[Byte](size + 1024.toUSize))
  def call(): Long = apart(stackalloc[Byte](twice(1024.toUSize)), stackalloc[Byte](twice(1024.toUSize)))
  def longs(count: CSize): Long =
    apart(stackalloc[Byte](count * sizeof[Long]), stackalloc[Byte](count * sizeof[Long]))
  def ubyte(n: UByte): Long = apart(stackalloc[Byte](n), stackalloc[Byte](n))
  def toUByte(n: Int): Long = apart(stackalloc[Byte](n.toUByte), stackalloc[Byte](n.toUByte))
  def toUShort(n: Int): Long = apart(stackalloc[Byte](n.toUShort), stackalloc[Byte](n.toUShort))
  def converted(n: Int): Long = apart(stackalloc[Byte](n.toUSize), stackalloc[Byte](n.toUSize))
  def truncated(n: Long): Long = {
    val size = Intrinsics.castLongToRawSize(n)
    apart(fromRawPtr(Intrinsics.stackalloc[Byte](castIntToRawSize(castRawSizeToInt(size)))),
      fromRawPtr(Intrinsics.stackalloc[Byte](castIntToRawSize(castRawSizeToInt(size)))))
  }

  /** Whether allocations of `size` bytes are as far `apart` as they should be: the least of several
   *  distances, as two allocations need not be neighbours.
   */
  def fits(size: Long)(apart: => Long): Boolean = {
    val least = (1 to 20).map(_ => apart).min
    least >= size && least < 2 * size
  }

  def main(args: Array[String]): Unit = {
    val n = 1024 + args.length
    val size = n.toUSize
    println(s"size * unsignedOf(..): ${fits(2048)(intrinsic(size))}")
    println(s"size * 2.toUSize: ${fits(2048)(product(size))}")
    println(s"size + 1024.toUSize: ${fits(2048)(sum(size))}")
    println(s"twice(1024.toUSize): ${fits(2048)(call())}")
    println(s"count * sizeof[Long]: ${fits(2048)(longs((n / 4).toUSize))}")
    println(s"200.toUByte: ${fits(200)(ubyte((n - 824).toUByte))}")
    println(s"n.toUByte: ${fits(200)(toUByte(n - 824))}")
    println(s"n.toUShort: ${fits(40000)(toUShort(n + 38976))}")
    println(s"n.toUSize: ${fits(2048)(converted(n * 2))}")
    println(s"castRawSizeToInt(2^32 + n): ${fits(1024)(truncated((1L << 32) + n))}")
  }
}
