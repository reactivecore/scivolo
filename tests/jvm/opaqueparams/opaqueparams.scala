/** Opaque types that stand for a type parameter of the trait an object inherits them from erase to its
  * argument, as `N.T` to `String` for `trait S[A] { opaque type T = A }` and `object N extends S[String]`.
  */
import scala.reflect.ClassTag

trait S[A] { opaque type T <: A = A; def mk(a: A): T = a }
trait V[A] { opaque type T = A; def mk(a: A): T = a; def un(t: T): A = t; def id(t: T): T = t }
object Str extends S[String]
object Num extends V[Int]
object Loc extends V[String] { def loc(t: T): T = t; override def id(t: T): T = t; val v: T = mk("v") }

trait HK[F[_]] { opaque type T[X] = F[X]; def mk[X](a: F[X]): T[X] = a }
object Arr extends HK[Array]
trait Two[A, B] { opaque type P = A | B; opaque type Q = A & B }
object Both extends Two[String, Comparable[String]]

/** An opaque type that overrides an abstract one, seen through a value of the abstract type's class. */
trait R[A] { type T; def mk(a: A): T }
trait RT[A] extends R[A] { override opaque type T = A; def mk(a: A): T = a }
object Age extends RT[Int]
trait Holder { val p: R[Int]; def x(t: p.T): p.T = t }
object Held extends Holder { val p: Age.type = Age }

class Members(val s: Str.T, var i: Num.T) {
  def a(n: Str.T, k: Num.T): Num.T = k
  def arrays(x: Array[Num.T], y: Array[Array[Str.T]]): Array[Str.T] = y(0)
  def over(x: Str.T): String = "string"
  def over(x: Num.T): String = "int"
  def hk(x: Arr.T[Int]) = x
  def two(x: Both.P, y: Both.Q) = y
  def path(x: S[String])(y: x.T) = y
  def list(x: List[Num.T]) = x
  def orNull(x: Num.T | Null) = x
  val held = Held.x(Age.mk(3))
}
class Value(val t: Num.T) extends AnyVal { def same: Value = this }
class Values { def v(x: Value): Value = x.same }
trait F[X] { def f(x: X): X }
trait Tag[C]
trait Tagged[A, C] { opaque type T = A & Tag[C]; def mk(a: A): T = a.asInstanceOf[T] }
trait Plain[A] { opaque type T = A; def mk(a: A): T = a }
object Count extends Plain[Int]
object Real extends Tagged[Double, String]
case class Point(x: Real.T)
class Bridged extends F[Num.T] { def f(x: Num.T): Num.T = x }

def erased(c: Class[?]): Unit = {
  val methods = c.getDeclaredMethods.map { m =>
    val params = m.getParameterTypes.filterNot(_.getName.matches(".*\\bS")).map(_.getName).mkString(", ")
    s"${m.getName}($params): ${m.getReturnType.getName}${if m.isBridge then " bridge" else ""}"
  }
  val fields = c.getDeclaredFields.filter(_.getName != "MODULE$").map(f => f.getName + ": " + f.getType.getName)
  println((methods ++ fields).sorted.mkString("\n"))
}

@main def opaqueparams(): Unit = {
  List(classOf[Members], Loc.getClass, classOf[Values], classOf[Bridged]).foreach(erased)
  println(classOf[Members].getMethod("list", classOf[List[?]]).toGenericString.split(' ')(1))
  println(classOf[Members].getMethod("orNull", classOf[Object]).getGenericReturnType)
  println(List(summon[ClassTag[Str.T]], summon[ClassTag[Num.T]], summon[ClassTag[Array[Loc.T]]]))
  val m = new Members(Str.mk("s"), Num.mk(1))
  m.i = Num.mk(5)
  println(Num.un(m.a(m.s, m.i)) + m.over(m.s) + m.over(m.i))
  println(List(new Array[Num.T](1).getClass.getName, Array(Str.mk("a")).getClass.getName))
  println(m.list(List(Num.mk(1))).map(x => Num.un(x) + 1))
  println(Num.un((new Bridged: F[Num.T]).f(Num.mk(2))) + Num.un((new Values).v(new Value(Num.mk(3))).t))
  println(Loc.un(Loc.id(Loc.v)))
  println(List(Count.mk(1)))
  val nan = Real.mk(Double.NaN)
  println(List(nan == nan, Point(nan) == Point(nan), Real.mk(0.0) == Real.mk(-0.0)))
}
