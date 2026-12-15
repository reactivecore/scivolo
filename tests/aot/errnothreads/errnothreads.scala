// `errno` of a failing blocking call, read after code that may stop for a collection, while other
// threads allocate, in an executable built with `--multithreading`.
import java.util.concurrent.atomic.AtomicBoolean
import scala.scalanative.libc.errno
import scala.scalanative.posix.errno.EBADF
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

/** Fails `read` `rounds` times; counts the rounds whose `errno` was not EBADF, read at once and
  * after allocating.
  */
def failingReads(rounds: Int): Int =
  val buf = stackalloc[Byte](1)
  var wrong = 0
  var i = 0
  while i < rounds do
    if unistd.read(-1, buf, 1.toUSize) != -1 || errno.errno != EBADF then wrong += 1
    unistd.read(-1, buf, 1.toUSize)
    build(200, i)
    if errno.errno != EBADF then wrong += 1
    i += 1
  wrong

@main def errnothreads(): Unit =
  println(failingReads(10))
  val running = new AtomicBoolean(true)
  val allocators = Array.fill(3)(new Thread(() => while running.get do build(10000, 0)))
  allocators.foreach(_.start())
  val wrong = new Array[Int](2)
  val readers = Array.tabulate(2)(i => new Thread(() => wrong(i) = failingReads(3000)))
  readers.foreach(_.start())
  readers.foreach(_.join())
  running.set(false)
  allocators.foreach(_.join())
  println(s"rounds with another errno: ${wrong.sum}")
