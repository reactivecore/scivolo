// Objects first used by several threads at once, in an executable built with `--multithreading`:
// one thread constructs each, the others wait for it; a constructor that throws leaves the object
// unusable.

import java.util.concurrent.CountDownLatch

object Lazy:
  val value = { Thread.sleep(50); 42 }

object Entered:
  val latch = CountDownLatch(1)

object Failing:
  val value: Int =
    Entered.latch.countDown()
    Thread.sleep(50)
    throw IllegalStateException("boom")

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

def readFailing(): String =
  try s"value ${Failing.value}"
  catch case e: Throwable => describe(e)

@main def moduleinit(): Unit =
  println(inThreads(4)(Lazy.value).mkString(" "))

  var first = ""
  val owner = Thread(() => first = readFailing())
  owner.start()
  Entered.latch.await()
  var second = ""
  val waiter = Thread(() => second = readFailing())
  waiter.start()
  owner.join()
  waiter.join()
  println(s"first: $first")
  println(s"second: $second")
  println(s"later: ${readFailing()}")
