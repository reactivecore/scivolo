class A; class B extends A
trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given a: Name[A] = new Name[A] { def n = "A" }
  given list: [T] => (e: Name[T]) => Name[List[T]] = new Name[List[T]] { def n = s"List[${e.n}]" }
  given pair: [T, U] => (e: Name[T], f: Name[U]) => Name[(T, U)] = new Name[(T, U)] { def n = s"(${e.n}, ${f.n})" }
}
def name[T](t: T)(using n: Name[T]): String = n.n

class S { type St; def get: St = null.asInstanceOf[St] }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
def ow[T](t: T): W[T] = of(t)
def oe[T](t: T): S { type St = T } = of(t)
def id[T](t: T): T = t
def two(s: S)(t: S): (s.St, t.St) = (s.get, t.get)

transparent inline def open(s: S): s.St = s.get
transparent inline def put(s: S)(a: s.St): s.St = a
transparent inline def both(s: S)(t: S): (s.St, t.St) = (s.get, t.get)

// Members of arguments whose variables have an instance already.
def settled(): Unit =
  println(both(oe(2))(of(1)))
  println(open(of(two(ow(1))(ow(2)))))
  println(name(open(if true then of(B()) else of(B()))))

// An expansion that is an argument, and arguments that are copied.
def arguments(): Unit =
  println(name(put(of(B()))(id(B()))))
  println(name(put(of(B()))(null)))
  println(name(both(of(id(B())))(of(1))))
  println(name(both(of(1))(of(id(B())))))

// Members bounded by a member of a stable value of their own prefix.
trait Module { type Id <: A; def id: Id }
class Service(val module: Module) {
  type Key <: module.Id
  def key: Key = module.id.asInstanceOf[Key]
  def raw: module.Id = module.id
  def keys: List[Key] = List(key)
}
transparent inline def raw(s: Service): Any = s.raw
transparent inline def key(s: Service): Any = s.key
transparent inline def keys(s: Service): Any = s.keys
def make = Service(new Module { type Id = B; def id = B() })

class Outer { class In { type F <: A; def f: F = B().asInstanceOf[F] }; def in = In() }
transparent inline def inner(o: Outer): Any = o.in.f
def outer = Outer()

// An expansion that selects a member keeps the reference: its type is no part of the union U.
def above[T, U >: T](t: T, u: U)(using m: Name[U], n: Name[T]): String = m.n + n.n
transparent inline def second[X](x: X, s: S): s.St = s.get
def defined: W[A] = of(A())
def references(): Unit =
  println(above(second(1, defined), 1))
  println(above(open(defined), 1))
  println(above(open(of(A())), 1))
  println(above(defined.get, 1))

@main def inlinemembertypes(): Unit =
  settled()
  arguments()
  println(name(raw(make)))
  println(name(key(make)))
  println(name(keys(make)))
  println(name(inner(outer)))
  references()
