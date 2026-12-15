import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
import scala.scalanative.posix.sys.types.pthread_t
import scala.scalanative.unsafe.*

/** Scala code that a thread C created runs overflows its stack and catches the error. */
object foreignoverflow {
  var caught = false

  @noinline def deep(n: Int): Int = if (n == 0) 0 else deep(n - 1) + 1

  val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
    try deep(Int.MaxValue)
    catch { case _: StackOverflowError => caught = true }
    null
  }

  def main(args: Array[String]): Unit = {
    val first = new Thread(() => ())
    first.start()
    first.join()

    val id = stackalloc[pthread_t]()
    pthread_create(id, null, start, null)
    pthread_join(!id, null)
    println(s"caught: $caught")
  }
}
