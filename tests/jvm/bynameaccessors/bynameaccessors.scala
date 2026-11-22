import scala.collection.mutable.ArrayBuffer

final class Reusable[T <: AnyRef] private (make: => T) {
  private val cache = ArrayBuffer[T](make)
  private var taken = 0

  inline def withInstance[R](action: T => R): R = {
    if (taken == cache.size)
      cache += make
    taken += 1
    try action(cache(taken - 1)) finally taken -= 1
  }
}

object Reusable {
  def apply[T <: AnyRef](make: => T): Reusable[T] = new Reusable[T](make)
}

@main def bynameaccessors =
  var n = 0
  val r = Reusable { n += 1; s"i$n" }
  println(r.withInstance(s => r.withInstance(t => s + t)))
  println(r.withInstance(s => s))
