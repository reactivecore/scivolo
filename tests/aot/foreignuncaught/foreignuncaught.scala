import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

/** An exception leaves the Scala code a thread C created runs: the program stops. */
object foreignuncaught {
  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    if (Thread.currentThread() ne null) throw new IllegalStateException("thrown into C")
    null
  }

  def main(args: Array[String]): Unit = {
    val first = new Thread(() => ())
    first.start()
    first.join()

    val id = stackalloc[pthread_t]()
    pthread_create(id, null, start, null)
    pthread_join(!id, null)
    System.err.println("joined")
  }
}
