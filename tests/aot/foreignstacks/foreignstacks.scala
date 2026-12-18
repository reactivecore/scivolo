import scala.scalanative.posix.pthread.*
import scala.scalanative.posix.sys.types.{pthread_attr_t, pthread_t}
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

/** Threads C created with stacks of 64 MB each call Scala code, one after the other; then a
 *  collection runs.
 */
object foreignstacks {
  val Threads = 8
  var sum = 0L

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    sum += List.tabulate(1000)(identity).sum
    null
  }

  def main(args: Array[String]): Unit = {
    val first = new Thread(() => ())
    first.start()
    first.join()

    val attr = stackalloc[Byte](pthread_attr_t_size).asInstanceOf[Ptr[pthread_attr_t]]
    pthread_attr_init(attr)
    pthread_attr_setstacksize(attr, (64L * 1024 * 1024).toCSize)
    val id = stackalloc[pthread_t]()
    for (_ <- 0 until Threads) {
      pthread_create(id, attr, start, null)
      pthread_join(!id, null)
    }
    System.gc()
    println(s"sum: $sum")
  }
}
