import java.util.concurrent.atomic.{AtomicInteger, AtomicLong}
import scala.scalanative.posix.pthread.{pthread_create, pthread_detach}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

/** 2000 detached threads C created, 16 at a time, each allocating in Scala code. */
object foreignchurn {
  val Batch = 16
  val Batches = 125
  val done = new AtomicInteger
  val sum = new AtomicLong

  def work(): Long = List.tabulate(100)(identity).sum

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    sum.addAndGet(work())
    done.incrementAndGet()
    null
  }

  def main(args: Array[String]): Unit = {
    // Initializes the modules the threads use before they start.
    work()
    val first = new Thread(() => ())
    first.start()
    first.join()

    val id = stackalloc[pthread_t]()
    for (batch <- 1 to Batches) {
      for (_ <- 0 until Batch) {
        pthread_create(id, null, start, null)
        pthread_detach(!id)
      }
      while (done.get() < batch * Batch) Thread.sleep(1)
    }
    println(s"threads: ${done.get()}, sum: ${sum.get()}")
  }
}
