/** Values with a type member, and givens that show the type a call is given. */
class A; class B extends A
trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given int: Name[Int] = new Name[Int] { def n = "Int" }
  given a: Name[A] = new Name[A] { def n = "A" }
  given list: [T] => (e: Name[T]) => Name[List[T]] = new Name[List[T]] { def n = s"List[${e.n}]" }
}
def name[T](t: T)(using n: Name[T]): String = n.n
trait S { type St; def get: St; def me: S { type St = S.this.St } = this }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; def get: T = t }
def shut(s: S): s.St = s.get
class Hold[T](t: T) { val e: W[T] = of(t); def d: W[T] = of(t) }
class Own[T](t: T) extends S { type St = List[T]; def get: List[T] = List(t) }
def pair(s: S): List[s.St] = List(s.get)
class Ow[T](t: T) extends S { type St = T; def get: T = t }
transparent inline def get(s: S): Any = s.get
trait G { type K; type R; def k: K; def f: K => R }
class Fixed[A](a: A) extends G { type K = Int; type R = Int; def k = 1; def f = _ + 1 }
def fixed = Fixed(1)
def same[A](a: A): G { type K = A } = new G { type K = A; type R = A; def k = a; def f = x => x }
def key(g: G): g.K = g.k
def fn(g: G): g.K => g.R = g.f

/** A member that stands for the parameter of its class: of a union neither `Any` nor `Int | String`. */
trait Kind[T] { def n: String }
trait LowKinds { given low: [T] => Kind[T] = new Kind[T] { def n = "other" } }
object Kind extends LowKinds {
  given any: Kind[Any] = new Kind[Any] { def n = "Any" }
  given union: Kind[Int | String] = new Kind[Int | String] { def n = "Int | String" }
}
def kind[T](t: T)(using k: Kind[T]): String = k.n
class Boxed[X](x: X) { type Y = X; def y: Y = x; val v: Y = x }
def boxed: Boxed[Int] = Boxed(1)
trait Stored { type St; def get: St; def me: Stored { type St = Stored.this.St } = this }
class Owner[X](x: X) extends Stored { type St = X; def get: X = x }
def owner: Owner[Int] | Owner[String] = Owner(1)
transparent inline def got(s: Stored): Any = s.get
transparent inline def mine(s: Stored): Any = s.me.get
class First extends Stored { type St = Int; def get = 1 }
class Second extends Stored { type St = String; def get = "s" }
def stored: First | Second = First()
def three: Owner[Int] | Owner[String] | Owner[Int] = Owner(1)
