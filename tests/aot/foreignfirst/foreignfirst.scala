import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

object foreignfirst {
  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    println("in a thread C created")
    null
  }

  def main(args: Array[String]): Unit = {
    val id = stackalloc[pthread_t]()
    pthread_create(id, null, start, null)
    pthread_join(!id, null)
    println("joined")
  }
}
