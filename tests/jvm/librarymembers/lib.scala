class A { override def toString = "A" }
class B extends A { override def toString = "B" }

trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given a: Name[A] = new Name[A] { def n = "A" }
  given any: Name[Any] = new Name[Any] { def n = "Any" }
  given list: [T] => (e: Name[T]) => Name[List[T]] = new Name[List[T]] { def n = s"List[${e.n}]" }
}
def name[T](t: T)(using n: Name[T]): String = n.n
def names[T, U >: T](t: T, u: U)(using m: Name[T], n: Name[U]): String = m.n + " " + n.n

trait S { type St; def get: St; def me: S { type St = S.this.St } = this }
def of[T](t: T): S { type St = T } = new S { type St = T; def get: T = t }
class Own[T](t: T) extends S { type St = T; def get: T = t }
def shut(s: S): s.St = s.get
transparent inline def me(s: S): Any = s.me.get
transparent inline def local(s: S): s.St = { val r = s.get; r }

trait Module { type Id <: A; def id: Id; type Other; def other: Other }
def module: Module = new Module { type Id = B; def id = B(); type Other = String; def other = "x" }
class Service(val m: Module) {
  type K <: m.Id; def k: K = m.id.asInstanceOf[K]
  type G >: m.Id; def g: G = m.id
  def id: m.Id = m.id
  def list: List[m.Id] = List(m.id)
  def function: m.Id => m.Other = x => m.other
  class In { type F <: m.Id; def f: F = m.id.asInstanceOf[F] }
  def in: In = In()
}
def service = Service(module)
transparent inline def bounded(s: Service): Any = s.k
transparent inline def above(s: Service): Any = s.g
transparent inline def id(s: Service): Any = s.id
transparent inline def list(s: Service): Any = s.list
transparent inline def function(s: Service): Any = s.function
transparent inline def inner(s: Service): Any = s.in.f

class Kinds { type G[X] <: List[X]; type E <: A; def v: G[E] = List(A()).asInstanceOf[G[E]] }
def kinds = Kinds()
transparent inline def kind(k: Kinds): Any = List(k.v)
