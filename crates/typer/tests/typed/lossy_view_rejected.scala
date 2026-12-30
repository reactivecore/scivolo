import scala.language.implicitConversions

class Box(val f: Any)

object Lossy:
  implicit def floatBox[T <: Float](f: T)(using T =:= Double): Box = Box(f)
  implicit def doubleBox(d: Double): Box = Box(d)

object Use:
  import Lossy.*
  val b: Box = 16777217
  val direct: Float = 16777217

object Exact:
  implicit def intBox(i: Int): Box = Box(i)
  implicit def wideBox(f: Float): Box = Box(f)

object UseExact:
  import Exact.*
  val b: Box = 16777217
