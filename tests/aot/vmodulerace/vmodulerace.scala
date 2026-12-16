// Virtual threads that start together, each waiting for an object another virtual thread
// constructs while the runtime constructs its own objects for the first waits.
import java.util.concurrent.CountDownLatch

object Started:
  val latch = new CountDownLatch(1)

object Slow:
  val value: Int =
    Started.latch.countDown()
    Thread.sleep(100)
    42

val Waiters = 256

@main def vmodulerace(): Unit =
  Started.latch
  val values = new Array[Int](Waiters + 1)
  val first = Thread.ofVirtual().start(() => values(0) = Slow.value)
  Started.latch.await()
  val waiters = Array.tabulate(Waiters)(i => Thread.ofVirtual().start(() => values(i + 1) = Slow.value))
  first.join()
  waiters.foreach(_.join())
  println(s"values ${values.distinct.mkString(" ")}")
