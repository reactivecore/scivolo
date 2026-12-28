trait A
trait B extends A
trait D
class S(val i: Int):
  def in() = println("this " + T.m[this.type])
trait Self { self: B => def in() = println("self " + T.m[this.type]) }
class P[A](val x: A) { type In = A; val y = 1; def head: A = x }

trait Evidence[T]
class Bounded[T: Evidence](val a: T)

trait Keyed { type K; type E <: Int }
trait Keys extends Keyed { type K = Int; type Z }
type Refined = Keyed { def zz: Int }
type RefinedMember = Keyed { type K = Int }
type RefinedBoth = (Keys & Product) { type K = Int }
trait Api:
  def a[U](u: U): U
  def b[U <: A](u: U, us: List[U]): Option[U]
  def c[U <: A, V <: U](v: V): V
  def d[F[_]](f: F[Int]): F[String]
  def e[F[X] <: Seq[X], V](f: F[V], v: V): V
  def f(x: String): x.type
  def g[U <: Comparable[U]](u: U): U & A
  def h[U <: A](u: U | Null): U | A

object Ids:
  opaque type Id = Int
  opaque type U = Id | String
  opaque type R = List[Id] { def x: Int }
  opaque type C = A & B
  opaque type L = [X] =>> List[X]
  opaque type Q[A] = P[A]
  opaque type N = P[Int]
  type AN = N
  type Up <: Id
  type F[X] = X match { case Int => Id; case String => List[Int] }
  type G[X] <: Id = X match { case Int => Id }
  val v: Id = 1
  val w: N = P(1)
  def abs[X, Y <: Id] =
    println("X " + T.m[X])
    println("Y " + T.m[Y])
    println("G[X] " + T.m[G[X]])
    println("F[X] " + T.m[F[X]])
  def in() =
    println("U " + T.m[U])
    println("Id | Nothing " + T.m[Id | Nothing])
    println("Id | Null " + T.m[Id | Null])
    println("R " + T.m[R])
    println("C " + T.m[C])
    println("L " + T.m[L])
    println("L[Int] " + T.m[L[Int]])
    println("Up " + T.m[Up])
    println("F " + T.m[F[Int]])
    println("G " + T.m[G[Int]])
    println("v " + T.m[v.type])
    println("Id & A " + T.m[Id & A])
    println("Id & Matchable " + T.m[Id & Matchable])
    println("Q " + T.members[Q[Int]])
    println("N " + T.members[N])
    println("AN " + T.members[AN])
    println("w " + T.members[w.type])

object Use:
  type M[X] = X match { case Int => List[Int] }
  def main(a: Array[String]): Unit =
    Ids.in()
    Ids.abs[Int, Nothing]
    S(1).in()
    (new Self with B {}).in()
    println("A & B " + T.m[A & B])
    println("B & A " + T.m[B & A])
    println("A & D " + T.m[A & D])
    println("A | B " + T.m[A | B])
    println("A | D " + T.m[A | D])
    println("Int | String " + T.m[Int | String])
    println("List | Vector " + T.m[List[Int] | Vector[Int]])
    println("A | Null " + T.m[A | Null])
    println("A | Nothing " + T.m[A | Nothing])
    println("refined " + T.m[List[Int] { def x: Int }])
    println("1 " + T.m[1])
    println("lambda " + T.m[[X] =>> List[X]])
    println("lambda Map " + T.m[[X] =>> Map[Int, X]])
    println("lambda param " + T.m[[X <: A] =>> X])
    println("lambda params " + T.m[[X <: A, Y <: X] =>> X | Y])
    println("lambda param | Null " + T.m[[X] =>> X | Null])
    println("lambda applied param " + T.m[[F[_]] =>> F[Int]])
    println("lambda bounded applied param " + T.m[[F[X] <: Seq[X]] =>> F[Int]])
    println("M " + T.m[M[Int]])
    println("poly " + T.m[[X] => X => X])
    println("dependent " + T.m[(x: Int) => x.type])
    println("Use " + T.m[Use.type])
    println("Nothing " + T.m[Nothing])
    println("out Q " + T.members[Ids.Q[Int]])
    println("out N " + T.members[Ids.N])
    println("out AN " + T.members[Ids.AN])
    println("out w " + T.members[Ids.w.type])
    println(T.signatures[Api])
    println("Refined " + T.typeMembers[Refined])
    println("RefinedMember " + T.typeMembers[RefinedMember])
    println("RefinedBoth " + T.typeMembers[RefinedBoth])
    println("prefix " + T.prefix[Int])
    println("java prefix " + T.prefix[java.lang.Integer])
    println("nested prefix " + T.prefix[scala.collection.mutable.StringBuilder])
    println("cases " + T.cases[[X] =>> X match { case Int => String; case List[t] => t }])
    println("applied methods " + T.appliedMethods[Bounded[Int]])
