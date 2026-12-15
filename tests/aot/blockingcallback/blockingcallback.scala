import java.util.concurrent.atomic.AtomicBoolean
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

@extern object sorting {
  @blocking def qsort(data: CVoidPtr, count: CSize, size: CSize, order: CFuncPtr2[CVoidPtr, CVoidPtr, CInt]): Unit =
    extern
}

@extern object gcStats {
  @name("scalanative_GC_stats_collection_total")
  def collections(): CSize = extern
}

/** C calls Scala code during a blocking call: the callback allocates while another thread's
 *  collections run, and throws through C. Prints the number of collections during the sorts to
 *  stderr.
 */
object blockingcallback {
  type Order = CFuncPtr2[CVoidPtr, CVoidPtr, CInt]

  var kept = List.empty[List[Int]]

  def int(at: CVoidPtr): Int = !at.asInstanceOf[Ptr[CInt]]

  val allocating: Order = (a: CVoidPtr, b: CVoidPtr) => {
    kept = List.tabulate(50)(_ + int(a)) :: kept.take(20)
    kept.head.head.compare(int(b))
  }
  val failing: Order = (a: CVoidPtr, b: CVoidPtr) =>
    if (int(a) != int(b)) throw new IllegalStateException("thrown into C") else 0

  /** `ints` sorted by C's `qsort`, called as a blocking function. */
  def sorted(ints: Seq[Int], order: Order): Seq[Int] = {
    val array = stackalloc[CInt](ints.length)
    for (i <- ints.indices) array(i) = ints(i)
    sorting.qsort(array, ints.length.toCSize, sizeof[CInt], order)
    ints.indices.map(array(_))
  }

  def main(args: Array[String]): Unit = {
    val stop = new AtomicBoolean
    val background = new Thread(() => {
      var list = List.empty[Int]
      while (!stop.get()) list = List.tabulate(1000)(identity)
    })
    background.start()

    val ints = Seq.tabulate(300)(i => i * 7919 % 1009)
    val before = gcStats.collections()
    val right = (0 until 10).forall(_ => sorted(ints, allocating) == ints.sorted)
    System.err.println(s"collections: ${gcStats.collections() - before}")
    val whole = kept.forall(list => list == List.tabulate(50)(_ + list.head))
    println(s"sorted: $right, kept lists whole: $whole")
    try println(sorted(Seq(2, 1), failing))
    catch { case e: IllegalStateException => println(s"caught: ${e.getMessage}") }
    println(s"after the exception: ${sorted(ints, allocating) == ints.sorted}")

    stop.set(true)
    background.join()
  }
}
