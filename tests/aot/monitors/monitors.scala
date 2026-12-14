// Monitors of heap objects and of objects that are static data of the executable (classes, string
// constants), in an executable built with `--multithreading`. Collections run only while no second
// thread does.

import java.util.concurrent.CountDownLatch

class Counter:
  private var count = 0
  def increment(): Unit = synchronized { count += 1 }
  def get: Int = synchronized(count)

/** Passes `turn` between two threads that wait for theirs. */
class PingPong(rounds: Int):
  private var turn = 0
  private var sum = 0
  def play(me: Int): Unit =
    for i <- 1 to rounds do
      synchronized {
        while turn != me do wait()
        sum += i
        turn = 1 - me
        notifyAll()
      }
  def result: Int = synchronized(sum)

def inThreads(n: Int)(body: Int => Unit): Unit =
  val threads = (0 until n).map(i => new Thread(() => body(i)))
  threads.foreach(_.start())
  threads.foreach(_.join())

/** Waits on `lock` until another thread notifies it, so that its monitor is a heap object. */
def waitAndNotify(lock: AnyRef): String =
  var notified = false
  val entered = new CountDownLatch(1)
  val waiter = new Thread(() =>
    lock.synchronized {
      entered.countDown()
      while !notified do lock.wait()
    }
  )
  waiter.start()
  entered.await()
  lock.synchronized {
    notified = true
    lock.notifyAll()
  }
  waiter.join()
  if Thread.holdsLock(lock) then "held" else "free"

/** Collects and fills the freed memory, so that a monitor the collector missed is overwritten. */
def churn(): Int =
  System.gc()
  var kept: List[Array[Int]] = Nil
  for i <- 1 to 2000 do kept = Array.fill(16)(-1) :: kept.take(1000)
  System.gc()
  kept.length

def illegal(body: => Unit): String =
  try { body; "no exception" }
  catch case _: IllegalMonitorStateException => "IllegalMonitorStateException"

@main def monitors(): Unit =
  // On one thread first: two threads must not initialize the library's objects at once (#596).
  val lock = new Object
  lock.synchronized(lock.synchronized(lock.wait(1)))
  println(Thread.holdsLock(lock))
  println(illegal(lock.notify()))
  println(illegal(lock.wait()))

  val counter = new Counter
  inThreads(4)(_ => for _ <- 1 to 10000 do counter.increment())
  println(counter.get)

  val game = new PingPong(1000)
  inThreads(2)(game.play)
  println(game.result)

  val static = List[AnyRef](classOf[Counter], "a constant", classOf[Runnable], classOf[Array[Int]])
  val locks = static ++ List(new Array[Int](3), lock)
  println(locks.map(waitAndNotify).mkString(" "))
  println(churn())
  println(locks.map(waitAndNotify).mkString(" "))
  println(locks.map(l => l.synchronized(Thread.holdsLock(l))).mkString(" "))

  println(classOf[Counter].getName + " " + "a constant".length + " " + locks(4).asInstanceOf[Array[Int]].length)
