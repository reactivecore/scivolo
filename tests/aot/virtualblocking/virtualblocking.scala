import java.util.concurrent.TimeUnit
import scala.scalanative.runtime.{VirtualThread, VirtualThreadScheduler}
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

@extern object clib {
  @blocking def qsort(data: CVoidPtr, count: CSize, size: CSize, order: CFuncPtr2[CVoidPtr, CVoidPtr, CInt]): Unit =
    extern
  @blocking def snprintf(to: CString, size: CSize, format: CString, args: Any*): CInt = extern
  @blocking def labs(n: CLong): CLong = extern
  def abs(n: CInt): CInt = extern
}

/** Records what it is told of its carriers, while `recording`. */
object scheduler extends VirtualThreadScheduler {
  @volatile var recording = false
  @volatile var failing = false
  @volatile var events = List.empty[String]

  def record(event: String): Unit = if (recording) events = event :: events

  def execute(task: Runnable): Unit = new Thread(task).start()
  def schedule(task: Runnable, delay: Long, unit: TimeUnit): VirtualThreadScheduler.Cancellable =
    throw new UnsupportedOperationException

  override def beginCarrierCompensatedBlock(carrier: Thread): Boolean = {
    record("begin")
    if (recording && failing) throw new IllegalStateException("no carrier")
    recording
  }
  override def endCarrierCompensatedBlock(carrier: Thread, attempted: Boolean): Unit = record("end")
}

/** The scheduler of a virtual thread is told before and after each call of a `@blocking` C function
 *  that the carrier may block, and only then.
 */
object virtualblocking {
  type Order = CFuncPtr2[CVoidPtr, CVoidPtr, CInt]

  val ordering: Order = (_: CVoidPtr, _: CVoidPtr) => { scheduler.record("callback"); 0 }
  val throwing: Order = (_: CVoidPtr, _: CVoidPtr) => throw new IllegalStateException("thrown into C")

  def sort(order: Order): String = {
    clib.qsort(stackalloc[CInt](2), 2.toCSize, sizeof[CInt], order)
    "sorted"
  }

  def print(): String = {
    val to = stackalloc[CChar](20)
    val length = clib.snprintf(to, 20.toCSize, c"%d-%d", 4, 2)
    s"$length ${fromCString(to)}"
  }

  /** Prints the result of `body` and what the scheduler was told during it. */
  def told(name: String)(body: => String): Unit = {
    scheduler.events = Nil
    scheduler.recording = true
    val result =
      try body
      catch { case e: IllegalStateException => s"caught ${e.getMessage}" }
    scheduler.recording = false
    println(s"$name: $result, ${scheduler.events.reverse.mkString("[", " ", "]")}")
  }

  def calls(): Unit = {
    told("blocking")(clib.labs(-3).toString)
    told("not blocking")(clib.abs(-3).toString)
    told("variadic")(print())
    told("callback")(sort(ordering))
    told("throwing callback")(sort(throwing))
    scheduler.failing = true
    told("throwing scheduler")(clib.labs(-3).toString)
    scheduler.failing = false
    told("after")(clib.labs(-4).toString)
  }

  def main(args: Array[String]): Unit = {
    VirtualThread.setDefaultScheduler(scheduler)
    Thread.ofVirtual().start(() => calls()).join()
    println("on a platform thread")
    calls()
  }
}
