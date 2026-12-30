package lib

trait Tag
object Own {
  opaque type T = Double
  opaque type G = Double & Tag
  def mk(d: Double): T = d
  def tag(d: Double): G = d.asInstanceOf[G]
}
trait S[A] {
  opaque type T = A
  opaque type G = A & Tag
  opaque type L[X] = A
  def mk(a: A): T = a
  def tag(a: A): G = a.asInstanceOf[G]
  def of[X](a: A): L[X] = a
  inline def same(a: T, b: T): Boolean = a == b
  inline def differ(a: G, b: G): Boolean = a != b
}
object Dbl extends S[Double]
object Flt extends S[Float]
