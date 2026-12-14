import scala.reflect.Selectable.reflectiveSelectable

object RefinedMemberVariance:
  def covariant[T <: { type G[+X]; val g: G[Int] }](t: T): t.G[Any] = t.g
  def contravariant[T <: { type H[-X]; def h: H[Any] }](t: T): t.H[Int] = t.h
  def mixed[T <: { type F[-A, +B]; def f: F[Any, Int] }](t: T): t.F[String, Any] = t.f
  def param(t: { type G[+X]; val g: G[Int] }): t.G[Any] = t.g
  def nested[T <: { type G[+X]; val g: G[G[Int]] }](t: T): t.G[t.G[Any]] = t.g
  def bounded[T <: { type G[+X] <: Seq[X]; val g: G[Int] }](t: T): Seq[Any] =
    val wider: t.G[Any] = t.g
    wider

  class P { type G[+X] = List[X]; val g: List[Int] = List(1) }
  class N { type G[+X] = List[X]; val g: List[List[Int]] = List(List(2)) }
  class Q { type H[-X] = X => String; def h: Any => String = x => s"<$x>" }
  class R { type F[-A, +B] = A => B; def f: Any => Int = _.toString.length }

  def main(args: Array[String]): Unit =
    val (p, q, r, n) = (new P, new Q, new R, new N)
    println(covariant(p))
    println(contravariant(q)(3))
    println(mixed(r)("four"))
    println(param(p))
    println(nested(n))
    println(bounded(p))
