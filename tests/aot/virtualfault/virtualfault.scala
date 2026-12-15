// Reads an inaccessible page of the program right below a virtual thread's stack mapping: the
// fault, which is no stack overflow, ends the process with its signal. The page is in a block the
// program reserved below a hole the stack took, or else the first of `Pages` pages below the stack
// where the system maps a page as asked. Without one the program says so and exits with status 2.
import scala.annotation.tailrec
import scala.scalanative.posix.sys.mman.*
import scala.scalanative.posix.unistd.{_SC_PAGESIZE, sysconf}
import scala.scalanative.runtime.{Intrinsics, fromRawPtr, toRawPtr}
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

@extern object ThreadInfo:
  @name("scalanative_currentThreadInfo")
  def current(): Ptr[Long] = extern

val page = sysconf(_SC_PAGESIZE).toLong
/** The pages below the stack mapping that may hold the inaccessible page. */
val Pages = 256
/** The size of a continuation's stack mapping (`STACK_SIZE` and a page in delimcc_oneshot.c). */
val StackMapping = (1L << 20) + page
/** The blocks of a stack mapping's size the program maps before the virtual thread starts. */
val Blocks = 64

def at(address: Long): Ptr[Byte] = fromRawPtr(Intrinsics.castLongToRawPtr(address))

def address(p: Ptr[Byte]): Long = Intrinsics.castRawPtrToLong(toRawPtr(p))

def mapInaccessible(hint: Long, size: Long): Long =
  address(mmap(at(hint), size.toCSize, PROT_NONE, MAP_PRIVATE | MAP_ANON, -1, 0))

/** Maps `Blocks` inaccessible blocks of a stack mapping's size, which fill the holes a new stack
 *  would take, and unmaps, from low to high, each one right above a kept one: a new stack then
 *  takes such a hole, above a kept block, where the system places a mapping in the lowest or the
 *  highest hole it fits. Returns the kept blocks.
 */
def reserve(): Array[Long] =
  val blocks = Array.fill(Blocks)(mapInaccessible(0L, StackMapping)).sorted
  val kept = blocks.map(_ != -1L)
  for i <- 1 until Blocks if kept(i) && kept(i - 1) && blocks(i - 1) == blocks(i) - StackMapping do
    munmap(at(blocks(i)), StackMapping.toCSize)
    kept(i) = false
  blocks.indices.filter(kept).map(blocks).toArray

/** The lowest address of the running stack's mapping, a page below the stack's top that the
 *  collector knows (`ThreadInfo.stackTop`).
 */
def stackMapping(): Long = ThreadInfo.current()(2) - page

/** Returns the highest of the `Pages` pages below `high`, from the `k`th on, that lies in one of
 *  the `kept` blocks or that the system maps there as asked, or 0.
 */
@tailrec def inaccessibleBelow(high: Long, kept: Array[Long], k: Int): Long =
  if k > Pages then 0L
  else
    val hint = high - k * page
    if kept.exists(b => hint >= b && hint < b + StackMapping) then hint
    else
      val got = mapInaccessible(hint, page)
      if got == hint then hint
      else
        if got != -1L then munmap(at(got), page.toCSize)
        inaccessibleBelow(high, kept, k + 1)

@main def virtualfault(): Unit =
  val kept = reserve()
  val t = Thread.ofVirtual().start { () =>
    val below = inaccessibleBelow(stackMapping(), kept, 1)
    if below == 0L then
      System.err.println(s"no inaccessible page of the program within $Pages pages below the stack")
      System.exit(2)
    println(!at(below))
  }
  t.join()
