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
