// Objects first used by several threads at once, in an executable built with `--multithreading`:
// one thread constructs each, the others wait for it; a constructor that throws, also one nested in
// another's, leaves its object and the enclosing one unusable for the waiters and later readers.

import java.util.concurrent.CountDownLatch

object Lazy:
  val value = { Thread.sleep(50); 42 }

/** The threads a constructor waits for, until each waits for its object. */
object Waiters:
  @volatile var threads: Seq[Thread] = Nil
  @volatile var entered = CountDownLatch(1)

  def awaitWaiting(): Unit =
    entered.countDown()
    val deadline = System.nanoTime() + 10_000_000_000L
    while threads.exists(_.getState() != Thread.State.WAITING) && System.nanoTime() < deadline do
      Thread.sleep(1)

object Failing:
  val value: Int =
    Waiters.awaitWaiting()
    throw IllegalStateException("boom")

object Inner:
  val value: Int =
    Waiters.awaitWaiting()
    throw IllegalStateException("inner")

object Outer:
  val value: Int = Inner.value + 1

def inThreads[T](n: Int)(body: => T): Seq[T] =
  val start = CountDownLatch(1)
  val results = Array.fill[Any](n)(null)
  val threads = (0 until n).map(i => Thread(() => { start.await(); results(i) = body }))
  threads.foreach(_.start())
  start.countDown()
  threads.foreach(_.join())
  results.toSeq.map(_.asInstanceOf[T])

def describe(e: Throwable): String =
  val cause = Option(e.getCause).map(c => s", caused by ${c.getClass.getName}").getOrElse("")
  s"${e.getClass.getName}: ${e.getMessage}$cause"

def read(value: => Int): String =
  try s"value $value"
  catch case e: Throwable => describe(e)

/** Reads `owned` on a thread and, once its constructor runs, each of `waited` on a thread of its
  * own, which the constructor waits for; prints what each got. */
def race(owned: => Int, waited: (String, () => Int)*): Unit =
  val results = Array.fill(waited.length + 1)("")
  val waiters = waited.zipWithIndex.map { case ((_, body), i) => Thread(() => results(i + 1) = read(body())) }
  Waiters.threads = waiters
  Waiters.entered = CountDownLatch(1)
  val owner = Thread(() => results(0) = read(owned))
  owner.start()
  Waiters.entered.await()
  waiters.foreach(_.start())
  owner.join()
  waiters.foreach(_.join())
  println(s"owner: ${results(0)}")
  for ((name, _), i) <- waited.zipWithIndex do println(s"waiter of $name: ${results(i + 1)}")

@main def moduleinit(): Unit =
  println(inThreads(4)(Lazy.value).mkString(" "))
  race(Failing.value, "Failing" -> (() => Failing.value))
  println(s"later: ${read(Failing.value)}")
  race(Outer.value, "Outer" -> (() => Outer.value), "Inner" -> (() => Inner.value))
  println(s"later: ${read(Outer.value)} / ${read(Inner.value)}")
