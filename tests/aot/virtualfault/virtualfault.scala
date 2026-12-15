// Reads the inaccessible memory right below a virtual thread's stack mapping, which the program
// reserved before: the fault, which is no stack overflow, ends the process with its signal.
import java.util.concurrent.CountDownLatch
import java.util.concurrent.locks.LockSupport
import scala.scalanative.posix.sys.mman.*
import scala.scalanative.posix.unistd.{_SC_PAGESIZE, sysconf}
import scala.scalanative.runtime.{Intrinsics, fromRawPtr, toRawPtr}
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

@extern object ThreadInfo:
  @name("scalanative_currentThreadInfo")
  def current(): Ptr[Long] = extern

val page = sysconf(_SC_PAGESIZE).toLong
/** The inaccessible memory the program reserves. */
val Reserved = 1L << 20
/** The size of a continuation's stack mapping (`STACK_SIZE` and a page in delimcc_oneshot.c). */
val StackMapping = (1L << 20) + page

def at(address: Long): Ptr[Byte] = fromRawPtr(Intrinsics.castLongToRawPtr(address))

def address(p: Ptr[Byte]): Long = Intrinsics.castRawPtrToLong(toRawPtr(p))

/** The lowest address of the running stack's mapping, a page below the stack's top that the
 *  collector knows (`ThreadInfo.stackTop`).
 */
def stackMapping(): Long = ThreadInfo.current()(2) - page

@main def virtualfault(): Unit =
  val parked = new CountDownLatch(1)
  Thread.ofVirtual().start { () =>
    parked.countDown()
    while true do LockSupport.park()
  }
  parked.await()
  val reserved = address(mmap(null, (Reserved + StackMapping).toCSize, PROT_NONE, MAP_PRIVATE | MAP_ANON, -1, 0))
  munmap(at(reserved + Reserved), StackMapping.toCSize)
  val t = Thread.ofVirtual().start { () =>
    val mapping = stackMapping()
    if mapping != reserved + Reserved then println("the stack is not above the reserved memory")
    else println(!at(mapping - page))
  }
  t.join()
