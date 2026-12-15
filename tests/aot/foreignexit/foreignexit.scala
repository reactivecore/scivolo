import java.lang.ref.WeakReference
import scala.scalanative.libc.stdlib
import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

/** The `Thread` that a thread C created gets in Scala code becomes garbage once the thread ends. */
object foreignexit {
  val Threads = 20
  val refs = new Array[WeakReference[Thread]](Threads)

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (arg: CVoidPtr) => {
    val slot = !arg.asInstanceOf[Ptr[CInt]]
    refs(slot) = new WeakReference(Thread.currentThread())
    null
  }
  val same: CFuncPtr2[CVoidPtr, CVoidPtr, CInt] = (_: CVoidPtr, _: CVoidPtr) => 0

  /** Calls Scala code from C on this thread, which releases the `Thread`s of the ended threads. */
  def callback(): Unit = {
    val two = stackalloc[CInt](2)
    stdlib.qsort(two, 2.toCSize, sizeof[CInt], same)
  }

  def main(args: Array[String]): Unit = {
    // Scala Native 0.5.13 hangs in the first thread C created unless a Thread started before.
    val first = new Thread(() => ())
    first.start()
    first.join()

    val id = stackalloc[pthread_t]()
    val slot = stackalloc[CInt]()
    for (i <- 0 until Threads) {
      !slot = i
      pthread_create(id, null, start, slot)
      pthread_join(!id, null)
    }
    callback()
    var tries = 0
    while (refs.exists(_.get() != null) && tries < 50) {
      System.gc()
      Thread.sleep(10)
      tries += 1
    }
    println(s"cleared: ${refs.count(_.get() == null)} of $Threads")
  }
}
