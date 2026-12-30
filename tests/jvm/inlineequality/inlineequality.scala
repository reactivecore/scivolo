/** `==` and `!=` on generic values of inline methods, which compare as primitive types where inlining
  * makes both sides one, so that `NaN` differs from itself and `0.0` equals `-0.0`; and of opaque types.
  */
inline def same[A](a: A, b: A): Boolean = a == b
inline def differ[A](a: A, b: A): Boolean = a != b
inline def mixed[A, B](a: A, b: B): Boolean = a == b
inline def nested[A](a: A, b: A): Boolean = same(a, b) || same(b, a)
inline def lambda[A](a: A): A => Boolean = x => x == a
inline def values[A](a: A, b: A): Boolean = { val x = a; val y: A = b; x == y }
inline def orNull[A](a: A | Null, b: A): Boolean = a == b
def bounded[X <: Double](x: X): Boolean = same(x, x)

trait Tag
trait S[A] {
  opaque type T = A
  opaque type U <: A = A
  def mk(a: A): T = a
  def mu(a: A): U = a
  inline def eq(a: T, b: T): Boolean = a == b
  inline def bnd(a: U, b: U): Boolean = a == b
  inline def any(a: T, b: Any): Boolean = a == b
  extension (t: T) inline def eqq(o: T): Boolean = t == o
}
object Dbl extends S[Double]
object Own { opaque type G = Double & Tag; def tag(d: Double): G = d.asInstanceOf[G] }
class Meter(val d: Double) extends AnyVal

@main def inlineequality(): Unit = {
  val (d, f) = (Double.NaN, Float.NaN)
  println((same(d, d), differ(d, d), nested(d, d), lambda(d)(d), values(d, d), orNull(d, d), bounded(d), same(f, f)))
  println((same(0.0, -0.0), same(1, 1), same(true, true), same(1L, 2L), same('a', 'a'), same("a", "a"), same((), ())))
  println((mixed(1, 1.0), mixed('a', 97), mixed(d, f), mixed(1, "a"), same(1.toByte, 1.toByte), same(1.toShort, 1.toShort)))
  println((same[Any](d, d), same[AnyVal](0.0, -0.0), same(new Meter(d), new Meter(d))))

  val (n, u, g) = (Dbl.mk(d), Dbl.mu(d), Own.tag(d))
  println((Dbl.eq(n, n), Dbl.bnd(u, u), Dbl.any(n, n), n.eqq(n), same(n, n), Dbl.eq(Dbl.mk(0.0), Dbl.mk(-0.0)), g == g))
  var v = n
  val set = () => v = Dbl.mk(d)
  set()
  println((v == v, v != v))
}
