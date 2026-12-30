import scala.reflect.ClassTag

/** Generic signatures and class tags of intersections, and signatures of type parameters applied
  * twice. */
class Bounds {
  def f[T <: AnyRef & Matchable](a: T): T = a
  def g[T <: Matchable & AnyRef](a: T): T = a
  def h[T <: AnyRef & Matchable & Comparable[T]](a: T): T = a
}

class Arrays {
  def f[T, U <: String](a: Array[T & U]): Int = a.length
  def g[T, U](a: Array[T & U]): Int = 1
}

class Curried[F[X] <: [A] =>> Any](val x: F[Int][String])

final case class Lng(v: Long) extends AnyVal
final case class Str(v: String) extends AnyVal

@main def intersectionsignatures(): Unit =
  for c <- List(classOf[Bounds], classOf[Arrays]); m <- c.getDeclaredMethods.sortBy(_.getName) do
    println(m.toGenericString)
    println(m.getTypeParameters.toList.map(_.getBounds.toList))
  println(classOf[Curried[?]].getMethod("x").getGenericReturnType)
  println(summon[ClassTag[Lng | Str & Serializable]])
