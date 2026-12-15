import java.util.concurrent.atomic.AtomicBoolean
import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

/** Threads C creates call Scala code: each allocates while collections run, locks and ends; many
 *  in a row, while a thread Scala started allocates too.
 */
object foreignthreads {
  val Threads = 4
  val Rounds = 50
  val Locks = 1000

  val mainThread = Thread.currentThread()
  val sums = new Array[Long](Threads)
  val threads = new Array[Thread](Threads)
  val lock = new Object
  var locked = 0
  var names = Set.empty[String]

  /** The sum of 200 lists built from `seed`, of which the last 20 stay alive. */
  def work(seed: Int): Long = {
    var kept = List.empty[List[Int]]
    var sum = 0L
    for (i <- 0 until 200) {
      kept = List.tabulate(100)(_ + seed + i) :: kept.take(20)
      sum += kept.head.sum
    }
    sum
  }

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (arg: CVoidPtr) => {
    val slot = !arg.asInstanceOf[Ptr[CInt]]
    sums(slot) = work(slot)
    val thread = Thread.currentThread()
    threads(slot) = thread
    for (_ <- 0 until Locks) lock.synchronized { locked += 1 }
    lock.synchronized {
      names += s"${thread.getName}, daemon ${thread.isDaemon}, main ${thread eq mainThread}"
    }
    null
  }

  def main(args: Array[String]): Unit = {
    val stop = new AtomicBoolean
    val background = new Thread(() => {
      var list = List.empty[Int]
      while (!stop.get()) list = List.tabulate(1000)(identity)
    })
    background.start()

    val expected = Seq.tabulate(Threads)(work)
    val ids = stackalloc[pthread_t](Threads)
    val slots = stackalloc[CInt](Threads)
    var right, distinct = true
    for (_ <- 0 until Rounds) {
      for (i <- 0 until Threads) {
        slots(i) = i
        pthread_create(ids + i, null, start, slots + i)
      }
      for (i <- 0 until Threads) pthread_join(ids(i), null)
      right &&= sums.toSeq == expected
      distinct &&= threads.distinct.length == Threads
    }
    stop.set(true)
    background.join()

    println(s"sums right: $right")
    println(s"threads distinct: $distinct")
    names.toSeq.sorted.foreach(println)
    println(s"locked: $locked of ${Rounds * Threads * Locks}")
  }
}
