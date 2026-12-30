/** Opaque types of value classes, also inherited ones: captured variables, local lazy values, partial
  * functions, type parameters bounded by one, varargs and arrays.
  */
class Meter(val i: Int) extends AnyVal { override def toString: String = "m" + i }
class Box[A](val a: A) extends AnyVal { override def toString: String = "b" + a }

object Own {
  opaque type T = Meter
  opaque type L[X] = Box[X]
  def mk(i: Int): T = new Meter(i)
  def box[X](x: X): L[X] = new Box(x)
}
trait S[A] { opaque type T = A; def mk(a: A): T = a }
object Inherited extends S[Meter]

trait F[A] { def f[X <: A](x: X): X }
object OwnF extends F[Own.T] { def f[X <: Own.T](x: X): X = x }
object InheritedF extends F[Inherited.T] { def f[X <: Inherited.T](x: X): X = x }

object Test {
  def bridged[A](f: F[A], a: A): A = f.f(a)

  def own(): Unit = {
    var v = Own.mk(1); val set = () => v = Own.mk(2); set()
    lazy val b = Own.box(3)
    lazy val z = Own.mk(4)
    println(List[Any](v, b, z, bridged(OwnF, z)))
    println(List(z).collect { case y if y == z => y })
    println(Array(z, z).length.toString + List(z) + Array(z)(0))
  }

  def inherited(): Unit = {
    def mk(i: Int) = Inherited.mk(new Meter(i))
    var v = mk(1); val set = () => v = mk(2); set()
    lazy val z = mk(4)
    println(List[Any](v, z, bridged(InheritedF, z)))
    println(List(z).collect { case y if y == z => y })
    println(Array(z, z).length.toString + List(z) + Array(z)(0))
  }

  def main(args: Array[String]): Unit = { own(); inherited() }
}
