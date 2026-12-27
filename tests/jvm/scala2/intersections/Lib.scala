package intersections

trait Universal[+V] extends Any

trait Plain

trait Sub extends Plain

class Base

class Derived extends Base

final class Both extends Derived with Sub

/** Methods whose types intersect type parameters of the method or the class. */
class Methods[C, D <: Base] {
  def universalSecond[V](v: V): V with Universal[V] = v.asInstanceOf[V with Universal[V]]
  def universalFirst[V](v: V): Universal[V] with V = v.asInstanceOf[Universal[V] with V]
  def plainSecond[V](v: V): V with Plain = v.asInstanceOf[V with Plain]
  def classSecond[V](v: V): V with Base = v.asInstanceOf[V with Base]
  def boundedByClass[V <: Base](v: V): Plain with V = v.asInstanceOf[Plain with V]
  def boundedByClassFirst[V <: Base](v: V): V with Plain = v.asInstanceOf[V with Plain]
  def boundedByTrait[V <: Sub](v: V): Plain with V = v.asInstanceOf[Plain with V]
  def boundedByDerived[V <: Derived](v: V): Base with V = v.asInstanceOf[Base with V]
  def boundedByBase[V <: Base](v: V): V with Derived = v.asInstanceOf[V with Derived]
  def boundedByIntersection[V <: Plain with Base](v: V): Universal[V] with V =
    v.asInstanceOf[Universal[V] with V]
  def boundedByParameter[V, W <: V](w: W): V with W = w
  def two[V, W](v: V): V with W = v.asInstanceOf[V with W]
  def twoOfOneBound[V <: Base, W <: Base, X <: Plain with W](v: V): V with X = v.asInstanceOf[V with X]
  def higherKinded[F[_], V](v: F[V]): F[V] with Plain = v.asInstanceOf[F[V] with Plain]
  def higherKindedBounded[F[_] <: Base, V](v: F[V]): Plain with F[V] = v.asInstanceOf[Plain with F[V]]
  def ofClass(c: C): C with Plain = c.asInstanceOf[C with Plain]
  def ofClassBounded(d: D): Plain with D = d.asInstanceOf[Plain with D]
  def argument[V](v: V with Plain): String = v.getClass.getSimpleName
  def argumentBounded[V <: Base](v: Plain with V): String = v.getClass.getSimpleName
}

/** Calls of methods a subclass may override. */
object Caller {
  def plainSecond(m: Methods[Both, Both], b: Both): Any = m.plainSecond(b)
  def argumentBounded(m: Methods[Both, Both], b: Both): String = m.argumentBounded(b)
}
