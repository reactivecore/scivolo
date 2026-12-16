import scala.scalanative.unsafe._
import scala.scalanative.libc.string.strlen

/** C string literals end in a NUL byte, also those whose length is a multiple of 8. */
object cstrings {
  private def len(s: CString): Long = strlen(s).toLong
  val a: Long = len(c"SSLCreateContext")
  val b: Long = len(c"SSLSetIOFuncs")
  val c: Long = len(c"12345678")
  val d: Long = len(c"1234567")

  def main(args: Array[String]): Unit = {
    println(a)
    println(b)
    println(c)
    println(d)
    println(fromCString(c"SSLCreateContext"))
  }
}
