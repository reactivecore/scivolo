// Reads address 16 on the main thread (argument `main`) or on a second thread (`thread`), or sends
// itself SIGSEGV (`raise`): the signal, which is no stack overflow, ends the process.
import scala.scalanative.libc.signal
import scala.scalanative.runtime.{Intrinsics, fromRawPtr}
import scala.scalanative.unsafe.*

def read(): Int = !fromRawPtr[Int](Intrinsics.castLongToRawPtr(16L))

@main def threadfault(where: String): Unit =
  if where == "main" then println(read())
  else if where == "raise" then
    signal.raise(signal.SIGSEGV)
    println("still running")
  else
    val t = new Thread(() => println(read()))
    t.start()
    t.join()
