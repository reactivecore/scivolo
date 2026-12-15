// Threads blocked in `Thread.sleep`, `wait` and a blocking `read` while the main thread collects,
// in an executable built with `--multithreading`; each checks the list it built before it blocked.
import scala.scalanative.posix.unistd
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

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

/** Allocates and collects. */
def churn(): Long =
  var total = 0L
  var i = 0
  while i < 50 do
    total += sum(build(20000, i))
    if i % 10 == 0 then System.gc()
    i += 1
  total

class Gate:
  private var open = false
  def await(): Unit = synchronized { while !open do wait() }
  def release(): Unit = synchronized { open = true; notifyAll() }

@main def blocked(): Unit =
  println(churn())
  val fds = stackalloc[CInt](2)
  unistd.pipe(fds)
  val (in, out) = (fds(0), fds(1))
  val gate = new Gate
  val results = new Array[String](3)

  def blockedIn(slot: Int, what: String)(block: => String): Thread =
    new Thread(() =>
      val mine = build(1000, slot)
      val got = block
      results(slot) = s"$what: $got ${sum(mine)}"
    )
  val threads = Array(
    blockedIn(0, "sleep") { Thread.sleep(500); "woke" },
    blockedIn(1, "wait") { gate.await(); "notified" },
    blockedIn(2, "read") {
      val buf = stackalloc[Byte](1)
      val n = unistd.read(in, buf, 1.toUSize)
      s"$n byte ${buf(0)}"
    }
  )
  threads.foreach(_.start())
  Thread.sleep(100)
  println(churn())
  gate.release()
  val byte = stackalloc[Byte](1)
  byte(0) = 42.toByte
  unistd.write(out, byte, 1.toUSize)
  threads.foreach(_.join())
  results.foreach(println)
