/** A member that takes as many type parameters as the argument of a parameter of any kind. */
trait Wrapped[X <: AnyKind] { type Y = X }

/** A polymorphic member a refinement gives another result. */
trait Box { def poly[A](x: A): Any }
class IntBox extends Box { def poly[A](x: A) = 8 }

/** A polymorphic member both sides of an intersection declare. */
trait Listed { def all[A](x: A): Seq[A] }
trait Each { def all[B](y: B): Iterable[B] }
class Twice extends Listed with Each { def all[C](z: C) = List(z, z) }

/** Givens for a union, an intersection and a match type in one search. */
type Elem[X] = X match
  case List[t] => t
  case _       => X
class Leaf
class Mark
trait Path[T] { def text: String }
trait LowPath {
  given leaf: Path[Leaf] = new Path[Leaf] { def text = "leaf" }
}
object Path extends LowPath {
  given union: [A, B] => (x: Path[A]) => Path[A | B] = new Path[A | B] { def text = "union " + x.text }
  given marked: [A] => (x: Path[Elem[A]]) => Path[A & Mark] = new Path[A & Mark] { def text = "marked " + x.text }
}
def path[T](t: T)(using x: Path[T]): String = x.text

/** Joins of results that are type members of the arguments. */
trait Name[T] { def n: String }
trait LowName { given low: [T] => Name[T] = new Name[T] { def n = "low" } }
object Name extends LowName { given bool: Name[Boolean] = new Name[Boolean] { def n = "Boolean" } }
trait Fun[A] { type R; def to(a: A): R }
type Aux[A, B] = Fun[A] { type R = B }
def const[A, B](b: B): Aux[A, B] = new Fun[A] { type R = B; def to(a: A) = b }
def fun[A, B](f: A => B): Fun[A] { type R = B } = new Fun[A] { type R = B; def to(a: A) = f(a) }
def run[A](g: Fun[A], a: A): g.R = g.to(a)
def pick[X](a: X, b: X): X = b
def named[T](t: T)(using n: Name[T]): String = n.n
object IntFun extends Fun[Int] { type R = Boolean; def to(a: Int) = a > 1 }

/** An opaque type an object inherits, which no constant converts to. */
trait Refined[A] { opaque type T = A & Mark }
object Age extends Refined[Int]
type Age = Age.T
