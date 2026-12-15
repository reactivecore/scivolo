// Virtual threads that allocate, throw, sleep, yield and park while collections run, so that they
// resume on other carriers; then a StackOverflowError caught in a virtual thread. With a small
// heap (`GC_MAXIMUM_HEAP_SIZE=2M`) collections run all the time. Prints the number of collections
// to stderr.
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.locks.LockSupport
import scala.scalanative.unsafe.*

@extern object GcStats:
  @name("scalanative_GC_stats_collection_total")
  def collections(): CSize = extern

final class Node(val value: Int, val next: Node)

def build(n: Int, seed: Int): Node =
  var list: Node = null
  var i = 0
  while i < n do
    list = new Node(i ^ seed, list)
    i += 1
  list

def sum(list: Node): Long =
  var s = 0L
  var p = list
  while p != null do
    s += p.value
    p = p.next
  s

val Threads = 32
val Rounds = 100

/** Builds lists across suspensions, keeping one across many; adds their sums to `total` except
 *  in every fifth round, which throws. */
def work(id: Int, total: AtomicLong, caught: AtomicLong): Unit =
  var kept = build(100, id)
  var round = 0
  while round < Rounds do
    val list = build(500, id)
    if round % 3 == 0 then Thread.sleep(1) else Thread.`yield`()
    try
      if round % 5 == 0 then throw new IllegalStateException(s"$id")
      total.addAndGet(sum(list) + sum(kept))
    catch case _: IllegalStateException => caught.incrementAndGet()
    if round % 7 == 0 then kept = list
    LockSupport.parkNanos(1000)
    round += 1

/** What `work` adds to its total, on one thread. */
def expected(id: Int): Long =
  var kept = build(100, id)
  var s = 0L
  for round <- 0 until Rounds do
    val list = build(500, id)
    if round % 5 != 0 then s += sum(list) + sum(kept)
    if round % 7 == 0 then kept = list
  s

def down(n: Int): Int = if n == 0 then 0 else 1 + down(n - 1)

@main def virtualthreads(): Unit =
  val (total, caught) = (new AtomicLong, new AtomicLong)
  val threads = Array.tabulate(Threads)(id => Thread.ofVirtual().start(() => work(id, total, caught)))
  threads.foreach(_.join())
  println(s"sum ok ${total.get == (0 until Threads).map(expected).sum}")
  println(s"caught ${caught.get}")

  var overflow = ""
  val deep = Thread.ofVirtual().start { () =>
    overflow =
      try s"no overflow: ${down(Int.MaxValue)}"
      catch case _: StackOverflowError => "StackOverflowError"
  }
  deep.join()
  println(overflow)
  System.err.println(s"collections: ${GcStats.collections()}")
