/** The classes of arrays whose elements have an applied class type parameter or abstract type. */
import scala.reflect.ClassTag
trait Dsl[U[_]](v: Any) { def on: U[Int] = v.asInstanceOf[U[Int]] }
class Def[O, G] extends Dsl[[X] =>> Def[O, X]](null)
class Li[O] extends Dsl[[X] =>> List[X]](List(1))
class Ar[O] extends Dsl[[X] =>> Array[X]](Array(1))
class Fx[F[X] <: Seq[X]](v: F[Int]) { def on: F[Int] = v }
class Tm { type U[X] <: List[X]; def on: U[Int] = null.asInstanceOf[U[Int]] }
class Id[O](o: O) extends Dsl[[X] =>> O](o)
class Tu[O](o: O) extends Dsl[[X] =>> (O, X)]((o, 1))
@main def boundclasstags(): Unit = {
  val a: Def[?, Int] = new Def[Int, Int]; println(Array(a.on).getClass)
  val b: Li[?] = Li[Int](); println(Array(b.on).getClass)
  val c: Ar[?] = Ar[Int](); println(Array(c.on).getClass)
  val t: Tu[?] = Tu(3); println(Array(t.on).getClass)
  val s: Id[? <: String] = Id("x"); println(Array(s.on).getClass)
  println(summon[ClassTag[a.type]])
  val u: Fx[?] = Fx(List(1)); println(Array(u.on).getClass)
  val v: Tm = Tm(); println(Array(v.on).getClass)
  println(arrayOf(List(1)).getClass)
  println(manifestOf(a.on))
  println(scala.compiletime.testing.typeChecks("manifest[v.U[Int]]"))
}
def manifestOf[T](t: T)(using m: scala.reflect.OptManifest[T]) = m
def arrayOf[F[X] <: List[X]](x: F[Int]) = Array(x)
