import java.lang.ref.WeakReference
import scala.scalanative.libc.stdlib
import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

/** A callback that throws into C after a thread C created ended: the `Thread` of that thread is
 *  released all the same.
 */
object throwrelease {
  var ref: WeakReference[Thread] = null

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    ref = new WeakReference(Thread.currentThread())
    null
  }

  val throwing: CFuncPtr2[CVoidPtr, CVoidPtr, CInt] = (_: CVoidPtr, _: CVoidPtr) => {
    val id = stackalloc[pthread_t]()
    pthread_create(id, null, start, null)
    pthread_join(!id, null)
    throw new IllegalStateException("thrown into C")
  }

  val same: CFuncPtr2[CVoidPtr, CVoidPtr, CInt] = (_: CVoidPtr, _: CVoidPtr) => 0

  def main(args: Array[String]): Unit = {
    val first = new Thread(() => ())
    first.start()
    first.join()

    val two = stackalloc[CInt](2)
    try stdlib.qsort(two, 2.toCSize, sizeof[CInt], throwing)
    catch { case e: IllegalStateException => println(s"caught: ${e.getMessage}") }
    stdlib.qsort(two, 2.toCSize, sizeof[CInt], same)
    var tries = 0
    while (ref.get() != null && tries < 50) {
      System.gc()
      Thread.sleep(10)
      tries += 1
    }
    println(s"cleared: ${ref.get() == null}")
  }
}
