/** Arguments that select a member of a call, and type variables bounded by them. */
import scala.reflect.ClassTag

class A
trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given a: Name[A] = new Name[A] { def n = "A" }
  given int: Name[Int] = new Name[Int] { def n = "Int" }
}
trait S { type St; def get: St }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; def get: T = t }
def written[T](t: T): S { type St = T } = of(t)
def shut(s: S): s.St = s.get
def id[T](t: T): T = t
class Cell[T](t: T) { def g: T = t }
class Hold[T](t: T) { val e: W[T] = of(t); def d: W[T] = e }

// The member of a covariant call keeps its reference, that of an invariant one is its type.
def first[T, U >: T](t: T, u: U)(using ClassTag[U]): T = t
def both[T, U >: T](t: T, u: U)(using m: Name[U], n: Name[T]): String = m.n + " " + n.n
def members(): Unit =
  println(first(List("a").head, 1).length)
  println(both(List(2).head, "a"))
  println(both(Cell(A()).g, 1))
  println(both(Cell(A()).g, A()))

// A bound that goes round among variables ordered by each other.
def len[T <: String](t: T): Int = t.length
def round(): Unit = println(len(id(Option(shut(of(id("a")))).getOrElse("b"))))

// The lower bound of an inner call reaches both variables of the outer one.
def wide[T, U >: T](t: T, u: U)(using m: Name[T], n: Name[U]): String = m.n + " " + n.n
def nested(): Unit =
  println(wide(shut(Hold(shut(of(A()))).e), 1))
  println(wide(shut(Hold(shut(of(A()))).e), A()))

// The parameter of `x => List(x)` is an element of the repeated parameter, not all of it.
def app[T, R](t: T)(f: T => R): R = f(t)
def nn[T]: List[T] = Nil
def second[T, U <: T](t: T, u: U): U = u
def repeated(): Unit = println(second(1, app(nn)(x => List(x))).head.size)

// Its lower bound `Nothing` conforms to a repeated parameter.
trait Elems[T] { def n: String }
object Elems {
  given any: Elems[List[Any]] = new Elems[List[Any]] { def n = "Any" }
  given nothing: Elems[List[Nothing]] = new Elems[List[Nothing]] { def n = "Nothing" }
}
def elems[T](t: T)(using e: Elems[T]): String = e.n
def copied(): Unit =
  println(elems(List(1, 2).foldLeft(Nil)((xs, i) => xs.flatMap(y => List(y)))))

// One type by its alias and written out in the branches of an argument.
transparent inline def open(s: S): Any = s.get
def branches(): Unit = println(len(open(if true then of("a") else written("a"))))

// A type member that refers to the parameter of a function value.
def values(): Unit =
  println(List(1).map(x => Hold(x).e).head.get + 1)
  println(Option(1).map(x => Hold(x).d).get.get + 1)
  println(List("a").map(x => Hold(x).e).map(_.get.length).head)

@main def calledmembers(): Unit =
  members()
  round()
  nested()
  repeated()
  copied()
  branches()
  values()
