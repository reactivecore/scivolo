import scala.scalanative.unsafe.{Ptr as P, sizeOf as size}
import scala.scalanative.unsafe.*

object NativeImports:
  def f(x: Int): Int = 1
  def f(x: String): Int = 2
  val p: Ptr[Int] = null
  val n = sizeOf[Int]
  val r = f(size[Long])
  def g(x: P[Byte]): Int = f(x.toString)
