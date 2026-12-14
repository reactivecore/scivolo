import java.lang.ref.{ReferenceQueue, WeakReference}
import scala.scalanative.libc.{signal, stdlib}
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

/** Scala code that C calls: it throws and catches, allocates, calls C again, overflows the stack and
 *  throws into C.
 */
object callbackthrow {
  type Order = CFuncPtr2[CVoidPtr, CVoidPtr, CInt]

  final class Greater(val a: Int, val b: Int) extends Exception(s"$a > $b")

  var caught = 0
  var lists = List.empty[List[Int]]
  var signals = ""

  def int(at: CVoidPtr): Int = !at.asInstanceOf[Ptr[CInt]]

  @noinline def refuseGreater(a: Int, b: Int): Unit = if (a > b) throw new Greater(a, b)

  def throwing(a: Int, b: Int): Int =
    try {
      refuseGreater(a, b)
      if (a == b) 0 else -1
    } catch {
      case e: Greater =>
        caught += 1
        e.a.compare(e.b)
    }

  def allocating(a: Int, b: Int): Int = {
    lists = List.tabulate(100)(_ + a) :: lists.take(50)
    if (a % 100 == 0) System.gc()
    lists.head.head.compare(b)
  }

  @noinline def deep(n: Int): Int = if (n == 0) 0 else deep(n - 1) + 1

  def overflowing(a: Int, b: Int): Int =
    try deep(Int.MaxValue)
    catch {
      case _: StackOverflowError =>
        caught += 1
        a.compare(b)
    }

  val throwingOrder: Order = (a: CVoidPtr, b: CVoidPtr) => throwing(int(a), int(b))
  val allocatingOrder: Order = (a: CVoidPtr, b: CVoidPtr) => allocating(int(a), int(b))
  val overflowingOrder: Order = (a: CVoidPtr, b: CVoidPtr) => overflowing(int(a), int(b))
  val nestedOrder: Order = (a: CVoidPtr, b: CVoidPtr) =>
    if (int(a) == int(b)) 0
    else if (sorted(Seq(int(a), int(b)), throwingOrder).head == int(a)) -1
    else 1
  val failingOrder: Order = (a: CVoidPtr, b: CVoidPtr) =>
    if (int(a) != int(b)) throw new IllegalStateException("thrown into C") else 0

  /** `ints` sorted by C's `qsort`. */
  def sorted(ints: Seq[Int], order: Order): Seq[Int] = {
    val array = stackalloc[CInt](ints.length)
    for (i <- ints.indices) array(i) = ints(i)
    stdlib.qsort(array, ints.length.toCSize, sizeof[CInt], order)
    ints.indices.map(array(_))
  }

  def check(name: String, n: Int, order: Order): Unit = {
    val ints = Seq.tabulate(n)(i => i * 7919 % 1009)
    caught = 0
    println(s"$name: ${sorted(ints, order) == ints.sorted}, caught ${caught > 0}")
  }

  @noinline def references(queue: ReferenceQueue[Array[Int]]): List[WeakReference[Array[Int]]] =
    List.fill(100)(new WeakReference(new Array[Int](100), queue))

  /** Whether cleared references reach their queue, which a function the collector calls does. */
  def cleared(): Boolean = {
    val queue = new ReferenceQueue[Array[Int]]
    val made = references(queue)
    var found = false
    var tries = 0
    while (!found && tries < 100) {
      System.gc()
      found = queue.poll() != null
      if (!found) Thread.sleep(10)
      tries += 1
    }
    found && made.exists(_.get() == null)
  }

  def main(args: Array[String]): Unit = {
    println(s"cleared: ${cleared()}")
    check("throwing", 1000, throwingOrder)
    check("allocating", 1000, allocatingOrder)
    check("nested", 200, nestedOrder)
    check("overflowing", 5, overflowingOrder)

    try println(sorted(Seq(2, 1), failingOrder))
    catch { case e: IllegalStateException => println(s"caught: ${e.getMessage}") }
    check("after an exception through C", 1000, throwingOrder)

    val handler: CFuncPtr1[CInt, Unit] = (_: CInt) => signals += s"signal ${throwing(2, 1)}"
    signal.signal(signal.SIGTERM, handler)
    signal.raise(signal.SIGTERM)
    println(signals)

    val last: CFuncPtr0[Unit] = () => println(s"at exit: ${throwing(2, 1)} ${allocating(2, 1)}")
    stdlib.atexit(last)
    println("end of main")
  }
}
