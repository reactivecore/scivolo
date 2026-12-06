package oracle

class Box { type T; type U = Int; val v: AnyRef = "" }
val a: Box = new Box
val b: Box = new Box
object O extends Box

class Outer { class Inner; class Sub extends Inner }
val outer1: Outer = new Outer
val outer2: Outer = new Outer

trait HK { type F[X] <: Seq[X]; type G[X] }
val hk: HK = null

opaque type Pos <: Int = Int

type L1 = [X] =>> List[X]
type L2 = [X] =>> Seq[X]
type Pair[+A] = (A, A)

trait Structural { def f(i: Int): Int; val x: Int }
class Impl extends Structural { def f(i: Int): Int = i; val x: Int = 1 }
type HasX = { val x: Int }
type HasF = { def f(i: Int): Int }
type HasFString = { def f(s: String): Int }
type BoxInt = Box { type T = Int }
type AB = Structural & Box

trait Animal
class Dog extends Animal
class Cov[+A]
class Contra[-A]
class Inv[A]

trait Coll[+A] { def head: A; def get(i: Int): A; val size: Int; type Elem <: A; type Repr <: Coll[A] }
trait Sink[-A] { def put(a: A): Unit }
trait Mapped[K, +V] extends Coll[(K, V)] { def key(k: K): Option[V] }
trait Sorted[A] extends Coll[A] { type Repr <: Sorted[A]; type Key = A }
abstract class Table[K, V] extends Mapped[K, V], Sorted[(K, V)]
trait Pipe[-A, +B] extends Sink[A], Coll[B]
abstract class IntPipe extends Pipe[Any, Int]
abstract class Names extends Table[String, Int], Sink[CharSequence]
type StrColl = Coll[String]
type Swap[A, B] = Mapped[B, A]
type CollR = Coll[Int] { type Repr <: Sorted[Int] }
type CollHead = Coll[Any] { def head: String }

trait Ord[A <: Ord[A]] { def cmp(a: A): Int }
abstract class Ver extends Ord[Ver]

class Graph { class Node; abstract class Edge extends Coll[Node]; type N = Node; val first: Node = Node() }
val g1: Graph = new Graph
val g2: Graph = new Graph
class Holder[T] { trait In extends Coll[T]; type Out = Inv[T]; def make(t: T): In = null }
val h: Holder[Int] = new Holder[Int]
object HS extends Holder[String]
trait SelfColl[A] { self: Coll[A] => }
trait Bounded { type E <: Coll[String]; def first: E }
val bd: Bounded = null
type M[X] = X match { case Int => Coll[Int]; case String => Sink[String] }
abstract class Deep extends IntPipe, Sorted[Int]

class Meters(val value: Double) extends AnyVal
class Wrap[A](val a: A) extends AnyVal
opaque type Id = Long
opaque type Name <: String = String
sealed trait Shape
final class Sq extends Shape
final class Ci extends Shape
type Elem[X] = X match { case Coll[t] => t; case Array[t] => t; case Any => X }
type IsInt[X] <: Boolean = X match { case Int => true; case _ => false }
type Last[T <: Tuple] = T match { case h *: EmptyTuple => h; case _ *: t => Last[t] }
type Pick[X] = X match { case Dog => Int; case Animal => String }
type Area[S] = S match { case Sq => Int; case Ci => Double }
type Opt[X] = X match { case Some[t] => t; case None.type => Nothing }
type Bnd[X <: Coll[Any]] = X match { case Coll[t] => Inv[t] }

object Sigs:
  def byName(x: => Int): Int = x
  def varargs(xs: Int*): Unit = ()
  def vc(m: Meters, w: Wrap[String]): Meters = m
  def opq(i: Id, n: Name, p: Pos): Id = i
  def gen[T <: Coll[Int]](t: T, a: Array[T]): T = t
  def genArr[T](a: Array[T], b: Array[Array[T]]): Array[T] = a
  def inter(x: Sink[String] & Coll[Int], y: Dog & Animal): Coll[Int] & Sink[String] = x
  def union(x: Int | String, y: Sq | Ci, z: Array[Int] | Array[Long]): Dog | Animal = null
  def matchy[X](x: Elem[X], y: M[Int], z: Area[Sq]): Elem[Coll[Int]] = ???
  def javaTypes(l: java.util.List[String], c: Comparable[Int]): java.lang.Integer = null
  def fun(f: Int => Int, g: (Int, String) => Unit): () => Int = null
  def unit(): Unit = ()
  def nothing(): Nothing = ???
  def unitByName(u: => Unit, a: Array[Unit]): Array[Nothing] = null
  def nul(n: Null): Null = n
  def arrays(a: Array[Meters], b: Array[Id], c: Array[? <: Animal], d: Array[Pos]): Array[Any] = null
  def tup(t: (Int, String), e: EmptyTuple, n: Int *: EmptyTuple): Tuple = t
  def path(n: g1.Node, t: a.T, o: O.type): bd.E = null.asInstanceOf[bd.E]
  def strs(s: String, c: CharSequence, x: Any, v: AnyVal): AnyRef = s
