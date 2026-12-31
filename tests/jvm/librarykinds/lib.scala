/** Arrays of a higher-kinded parameter or member, which erase to Object. */
trait Sized { type H[_]; def unary[F[_]](x: Array[F[Int]]): Int; def member(x: Array[H[Int]]): Int }
class ListSized extends Sized {
  type H[X] = List[X]
  def unary[F[_]](x: Array[F[Int]]): Int = x.length
  def member(x: Array[List[Int]]): Int = x.length + 1
}

/** Members found through a self type: not the private one, and the alias rather than the abstract one. */
trait Hidden { private type W = String; def a: Any = "a": W }
trait Shown { type W = Boolean }
trait Both { this: Hidden & Shown => def c: W = true }
trait Bus { type Event; def publish(e: Event): String = "event " + e }
trait Ints { this: Bus => type Event = Int }
trait Again { this: Bus & Ints => def twice(e: Event): Event = e * 2 }
abstract class IntBus extends Bus with Ints with Again

/** Results that name a member on a longer path of an argument. */
trait Name[T] { def n: String }
object Name {
  given low: [T] => Name[T] = new Name[T] { def n = "other" }
  given int: Name[Int] = new Name[Int] { def n = "Int" }
}
trait Node { type T; val in: Node }
class In[T]
def show[T](i: In[T])(using n: Name[T]): String = n.n
def next(a: Node): In[a.in.T] = In()
def third(a: Node): In[a.in.in.in.T] = In()
def send[T](i: In[T], t: T): T = t
object Loop extends Node { type T = String; val in: Node { type T = Int } = new Node { type T = Int; val in = Loop } }
class Start extends Node { type T = Boolean; val in: Loop.type = Loop }

/** Bounded higher-kinded members, and an abstract class whose arguments an expected type gives. */
trait Tree[+T] { type This[+X] <: Tree[X]; def typed[X](x: X): This[X]; def text: String }
class Leaf[+T](val text: String) extends Tree[T] { type This[+X] = Leaf[X]; def typed[X](x: X) = Leaf(text + x) }
class Lists { type U[X] <: List[X]; def on: U[Int] = List(1).asInstanceOf[U[Int]] }
abstract class Sorted[T] extends Ordering[T] { def text = "sorted" }
