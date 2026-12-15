import java.util.concurrent.atomic.AtomicBoolean
import scala.scalanative.libc.stdlib
import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

@extern object blockingsort {
  @blocking def qsort(data: CVoidPtr, count: CSize, size: CSize, order: CFuncPtr2[CVoidPtr, CVoidPtr, CInt]): Unit =
    extern
}

/** Threads C created sort with a blocking `qsort` whose comparator sorts with a plain one, while a
 *  Scala thread allocates.
 */
object foreignnested {
  type Order = CFuncPtr2[CVoidPtr, CVoidPtr, CInt]
  val Threads = 4

  def int(at: CVoidPtr): Int = !at.asInstanceOf[Ptr[CInt]]

  val inner: Order = (a: CVoidPtr, b: CVoidPtr) => List.fill(10)(int(a)).head.compare(int(b))

  val outer: Order = (a: CVoidPtr, b: CVoidPtr) => {
    val pair = stackalloc[CInt](2)
    pair(0) = int(b)
    pair(1) = int(a)
    stdlib.qsort(pair, 2.toCSize, sizeof[CInt], inner)
    if (pair(0) == pair(1)) 0 else if (pair(0) == int(a)) -1 else 1
  }

  val right = new Array[Boolean](Threads)

  def sortsRight(slot: Int, rounds: Int): Boolean = {
    val ints = Seq.tabulate(300)(i => (i + slot) * 7919 % 1009)
    var ok = true
    for (_ <- 0 until rounds) {
      val array = stackalloc[CInt](ints.length)
      for (i <- ints.indices) array(i) = ints(i)
      blockingsort.qsort(array, ints.length.toCSize, sizeof[CInt], outer)
      ok &&= ints.indices.map(array(_)) == ints.sorted
    }
    ok
  }

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (arg: CVoidPtr) => {
    val slot = !arg.asInstanceOf[Ptr[CInt]]
    right(slot) = sortsRight(slot, 5)
    null
  }

  def main(args: Array[String]): Unit = {
    // Initializes the modules the threads use before they start.
    sortsRight(0, 1)
    val stop = new AtomicBoolean
    val background = new Thread(() => {
      var list = List.empty[Int]
      while (!stop.get()) list = List.tabulate(1000)(identity)
    })
    background.start()

    val ids = stackalloc[pthread_t](Threads)
    val slots = stackalloc[CInt](Threads)
    for (i <- 0 until Threads) {
      slots(i) = i
      pthread_create(ids + i, null, start, slots + i)
    }
    for (i <- 0 until Threads) pthread_join(ids(i), null)
    stop.set(true)
    background.join()
    println(s"sorted: ${right.toSeq}")
  }
}
