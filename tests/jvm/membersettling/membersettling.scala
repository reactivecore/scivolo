class A; class B extends A
trait Name[T] { def n: String }
trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
object Name extends Low {
  given a: Name[A] = new Name[A] { def n = "A" }
  given int: Name[Int] = new Name[Int] { def n = "Int" }
  given list: [T] => (e: Name[T]) => Name[List[T]] = new Name[List[T]] { def n = s"List[${e.n}]" }
}
def name[T](t: T)(using n: Name[T]): String = n.n

trait S { type St; def get: St }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; def get: T = t }
def shut(s: S): s.St = s.get
def id[T](t: T): T = t
class Ow[T](t: T) extends S { type St = T; def get: T = t }
class Hold[T](t: T) { val e: W[T] = of(t); def g: T = t }

// Variables ordered through a type member: T of `bounded` is settled before its given is searched.
def bounded[T <: A](a: T)(using n: Name[T]): String = n.n
def applied[F[X] >: List[X], T](t: F[T])(using n: Name[T]): String = n.n
def ofList[T](t: T): W[List[T]] = of(List(t))

// A member of a value selected on a call.
def selected(): Unit =
  println(name(List(shut(Hold(A()).e))))
  println(name(List(shut((of(B()), 1)._1))))

// A parameterless method of a call, with a second parameter above the first.
def above[T, U >: T](t: T, u: U)(using m: Name[U], n: Name[T]): String = m.n + n.n

// Variables in the declared bound of a parameter, of the same clause and of an earlier call.
class Lst[T, U >: List[T]](val t: T, val u: U)
def bounds(): Unit =
  val c = List(Lst(1, List(1))) ++ List(Lst("s", List("s")))
  val m = Map(1 -> Lst(1, List(1))) ++ Map(2 -> Lst("s", List("s")))
  val o = Option(Lst(1, List(1))).getOrElse(Lst("s", List("s")))
  println(c.size + m.size)

// A union of two values whose members became equal.
def unions(c: Boolean): Unit =
  println(name(shut(if c then Ow(1) else Ow(2))))
  println(name(Option(shut(if c then Ow(1) else Ow(2))).getOrElse(1)))
  println(name(1 :: List(shut(if c then Ow("s") else Ow("t")))))
  println(List(shut(if c then Ow(1) else Ow(2))).sum)

// Bounds passed on along nested calls keep the given of the innermost one.
class N
trait E[T] { def s: String }
object E {
  given str: E[String] = new E[String] { def s = "String" }
  given fun: [T] => (e: E[T]) => E[N => T] = new E[N => T] { def s = s"N => ${e.s}" }
}
def found[T](using e: E[T]): Option[T] = { println(e.s); None }
def push[T](e: Option[N => T]): Option[T] = e.map(_(N()))
def nested(): Option[String] = push(push(found))

@main def membersettling(): Unit =
  println(bounded(shut(of(id(shut(of(B())))))))
  println(applied(shut(ofList(shut(of(B()))))))
  selected()
  println(above(Hold(A()).g, 1))
  println(above(Hold(1).g, "a"))
  bounds()
  unions(true)
  println(nested())
