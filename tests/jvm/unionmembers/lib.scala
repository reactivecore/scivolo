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
