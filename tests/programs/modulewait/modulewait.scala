//> using scala 3.9.0

import java.util.concurrent.CountDownLatch

object Control:
  val entered = CountDownLatch(1)
  val proceed = CountDownLatch(1)

object Slow:
  Control.entered.countDown()
  Control.proceed.await()
  val value = 42

/** A thread waiting for another thread's module construction is `WAITING` and not interrupted. */
@main def modulewait(): Unit =
  val owner = Thread(() => println(Slow.value))
  owner.start()
  Control.entered.await()
  var interrupted = false
  val waiter = Thread: () =>
    val v = Slow.value
    interrupted = Thread.currentThread().isInterrupted()
    println(v)
  waiter.start()
  val deadline = System.nanoTime() + 10_000_000_000L
  while waiter.getState() != Thread.State.WAITING && System.nanoTime() < deadline do Thread.sleep(1)
  println(waiter.getState())
  waiter.interrupt()
  Thread.sleep(50)
  Control.proceed.countDown()
  owner.join()
  waiter.join()
  println(s"interrupt status kept: $interrupted")
