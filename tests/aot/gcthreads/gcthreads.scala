// Threads that allocate and lock while collections run, in an executable built with
// `--multithreading`; with a small heap (`GC_MAXIMUM_HEAP_SIZE=16M`) collections run all the time.
// Prints the number of collections to stderr.
import scala.scalanative.unsafe.*

@extern object GcStats:
  @name("scalanative_GC_stats_collection_total")
  def collections(): CSize = extern

final class Node(val value: Int, val next: Node)

def build(n: Int, seed: Int): Node =
  var list: Node = null
  var i = 0
  while i < n do
    list = new Node(seed + i, list)
    i += 1
  list

def sum(list: Node): Long =
  var s = 0L
  var p = list
  while p != null do
    s += p.value
    p = p.next
  s

class Counter:
  private var total = 0L
  def add(k: Long): Unit = synchronized { total += k }
  def get: Long = synchronized(total)

/** Builds lists while other threads do, keeping one across many collections. */
def work(id: Int, counter: Counter): Unit =
  var kept = build(1000, id)
  var round = 0
  while round < 200 do
    val list = build(5000, round)
    counter.add(sum(list))
    if round % 50 == 0 then kept = build(1000, id)
    round += 1
  counter.add(sum(kept))

@main def gcthreads(): Unit =
  // On one thread first: two threads must not initialize the library's objects at once (#596).
  val warm = new Counter
  work(0, warm)
  println(warm.get)

  val counter = new Counter
  val threads = Array.tabulate(4)(id => new Thread(() => work(id, counter)))
  threads.foreach(_.start())
  threads.foreach(_.join())
  println(counter.get)
  System.err.println(s"collections: ${GcStats.collections()}")
