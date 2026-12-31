trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given int: Name[Int] = new Name[Int] { def n = "Int" }
  given list: [T] => (e: Name[T]) => Name[List[T]] = new Name[List[T]] { def n = s"List[${e.n}]" }
}
def name[T](t: T)(using n: Name[T]): String = n.n

trait S { type St; def get: St }
type Upto[T] = S { type St <: T }
def upto[T](t: T): Upto[T] = new S { type St = T; def get: T = t }.asInstanceOf[Upto[T]]

trait P { type A; type B <: List[A]; val s: S; def a: A; def b: B }
type PUpto[T] = P { type A <: T; val s: Upto[T] }
def pUpto[T](t: T): PUpto[T] =
  new P { type A = T; type B = List[T]; val s: Upto[T] = upto(t); def a: A = t; def b: B = List(t) }
    .asInstanceOf[PUpto[T]]

trait F { type U <: List[U]; def u: U }
def nested: F = new F { type U = Nil.type; def u: U = Nil }

transparent inline def open(s: S): s.St = s.get
transparent inline def list(s: S): Any = List(s.get)
transparent inline def member(p: P): Any = p.b
transparent inline def path(p: P): Any = p.s.get
transparent inline def own(f: F): Any = f.u
def shut(s: S): s.St = s.get

@main def inlinememberbounds(): Unit =
  println(name(open(upto(1))))
  println(name(open(upto[Int](1))))
  println(name(shut(upto(1))))
  println(name(list(upto(1))))
  println(name(member(pUpto(1))))
  println(name(path(pUpto(1))))
  println(name(own(nested)))
  val v = upto(1)
  println(name(open(v)))
