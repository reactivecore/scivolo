// Object construction in an executable built with `--multithreading`: a constructor that uses its
// own object again through another one sees it unfinished, as on the JVM; and a chain of
// constructors that allocate while collections run, raced by 8 threads, runs once.

import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicInteger

object A:
  val x = B.y
  val z = 7

object B:
  val y = A.z

object Runs:
  val count = AtomicInteger()

/** Allocates about 2 MB, most of it garbage at once, and sums it. */
def build(seed: Int): Long =
  Runs.count.incrementAndGet()
  var sum = 0L
  for k <- 0 until 20000 do sum += Array.fill(6)(k + seed).sum + List(k, seed).length
  sum

object C1:
  val sum: Long = build(1) + C2.sum
object C2:
  val sum: Long = build(2) + C3.sum
object C3:
  val sum: Long = build(3) + C4.sum
object C4:
  val sum: Long = build(4) + C5.sum
object C5:
  val sum: Long = build(5)

@main def modulechain(): Unit =
  println(s"A.x ${A.x} A.z ${A.z} B.y ${B.y}")

  val start = CountDownLatch(1)
  val results = new Array[Long](8)
  val threads = (0 until 8).map { i =>
    Thread { () =>
      start.await()
      results(i) = i % 4 match
        case 0 => C1.sum
        case 1 => C3.sum
        case 2 => C5.sum + C1.sum
        case _ => C2.sum
    }
  }
  threads.foreach(_.start())
  start.countDown()
  threads.foreach(_.join())
  println(results.mkString(" "))
  println(s"constructors run: ${Runs.count.get}")
