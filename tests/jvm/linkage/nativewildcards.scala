import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

object NativeWildcards:
  val p: Ptr[Int] = null
  val q: p.type = p
  def f(o: _root_.scala.Any) = o match
    case Tag(y) => y.size
    case z: CStruct => z
  def g[T: Tag](t: T) = t
  extension (x: Ptr[Byte]) def h = x

@main def m = println(sizeOf[Int])
