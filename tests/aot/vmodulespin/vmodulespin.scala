// Virtual threads that wait for objects other threads construct: a waiter is RUNNABLE, as on the
// JVM; waiters of a constructor that throws see NoClassDefFoundError; a constructor waits for
// another object's construction on a third thread.
import java.util.concurrent.CountDownLatch

class Latch:
  val started = new CountDownLatch(1)

object Started:
  val slow, failing, inner = new Latch

object Slow:
  val value: Int =
    Started.slow.started.countDown()
    Thread.sleep(1000)
    42

object Failing:
  val value: Int =
    Started.failing.started.countDown()
    Thread.sleep(100)
    throw IllegalStateException("boom")

object Inner:
  val value: Int =
    Started.inner.started.countDown()
    Thread.sleep(100)
    1

object Outer:
  val value: Int = Inner.value + 1

def read(value: => Int): String =
  try s"value $value"
  catch
    case e: Throwable =>
      val cause = Option(e.getCause).map(c => s", caused by ${c.getClass.getName}").getOrElse("")
      s"${e.getClass.getName}$cause"

/** Constructs `owned` on a platform thread and reads `waited` on `count` virtual threads once
  * the construction has started; prints what the waiters got. */
def race(latch: Latch, owned: => Int, count: Int)(waited: => Int): Unit =
  val owner = Thread.ofPlatform().start(() => read(owned))
  latch.started.await()
  val results = new Array[String](count)
  val waiters = Array.tabulate(count)(i => Thread.ofVirtual().start(() => results(i) = read(waited)))
  waiters.foreach(_.join())
  owner.join()
  println(results.distinct.mkString(" / "))

@main def vmodulespin(): Unit =
  Started.slow
  val owner = Thread.ofPlatform().start(() => Slow.value)
  Started.slow.started.await()
  val waiter = Thread.ofVirtual().start(() => Slow.value)
  Thread.sleep(100)
  println(s"waiter ${waiter.getState()}")
  waiter.join()
  owner.join()
  race(Started.failing, Failing.value, 16)(Failing.value)
  race(Started.inner, Inner.value, 16)(Outer.value)
