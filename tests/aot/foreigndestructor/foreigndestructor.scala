import java.util.concurrent.atomic.AtomicInteger
import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

@extern object keys {
  def pthread_key_create(key: Ptr[CUnsignedLong], destructor: CFuncPtr1[CVoidPtr, Unit]): CInt = extern
  def pthread_setspecific(key: CUnsignedLong, value: CVoidPtr): CInt = extern
}

/** Threads C created, 16 at a time, call Scala code again from a destructor of a thread-local value,
 *  which sets the value once more: then also after the destructor that ends their `Thread`. */
object foreigndestructor {
  val Threads = 16
  val Rounds = 60
  val Calls = 3
  val key = new Array[CUnsignedLong](1)
  val calls = new AtomicInteger
  val wrong = new AtomicInteger

  /** Builds lists while other threads do, and counts those another thread wrote to. */
  def work(): Unit = {
    val seed = calls.incrementAndGet()
    val lists = List.tabulate(50)(i => List.tabulate(100)(j => Pair(seed + i, j)))
    val right = lists.zipWithIndex.forall((l, i) => l.zipWithIndex.forall((p, j) => p.a == seed + i && p.b == j))
    if (!right) wrong.incrementAndGet()
  }

  val destructor: CFuncPtr1[CVoidPtr, Unit] = (left: CVoidPtr) => {
    work()
    val n = left.asInstanceOf[Ptr[CInt]]
    !n = !n - 1
    if (!n > 0) keys.pthread_setspecific(key(0), left)
    ()
  }

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (left: CVoidPtr) => {
    work()
    keys.pthread_setspecific(key(0), left)
    null
  }

  def main(args: Array[String]): Unit = {
    val created = stackalloc[CUnsignedLong]()
    keys.pthread_key_create(created, destructor)
    key(0) = !created
    val ids = stackalloc[pthread_t](Threads)
    val left = stackalloc[CInt](Threads)
    for (_ <- 0 until Rounds) {
      for (i <- 0 until Threads) {
        left(i) = Calls - 1
        pthread_create(ids + i, null, start, left + i)
      }
      for (i <- 0 until Threads) pthread_join(ids(i), null)
    }
    println(s"calls: ${calls.get()}, wrong: ${wrong.get()}")
  }
}

case class Pair(a: Int, b: Int)
