trait N[T]:
  def n: String
trait Lo:
  given low: [T] => N[T] = new N[T] { def n = "low" }
class An:
  def v: Any = 1
class Do extends An:
  override def v: Int = 2
object N extends Lo:
  given int: N[Int] = new N[Int] { def n = "Int" }
  given some: N[Some[Int]] = new N[Some[Int]] { def n = "Some[Int]" }
  given option: N[Option[Int]] = new N[Option[Int]] { def n = "Option[Int]" }
  given an: N[An] = new N[An] { def n = "An" }
  given anOption: N[Option[An]] = new N[Option[An]] { def n = "Option[An]" }

class S:
  type St
  def get: St = null.asInstanceOf[St]
type W[T] = S { type St = T }

def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
class Own[T](t: T) extends S { type St = T; override def get: T = t }
class Inherited[T](t: T) extends S { type St = T; override def get: St = t }
class Value[T](override val get: T) extends S { type St = T }
class H:
  def h(f: Int => Int): Do = Do()
def bounded[T <: An](t: T): W[T] = new S { type St = T; override def get: T = t }
def name[T](t: T)(using n: N[T]): String = n.n

transparent inline def open(s: S): s.St = s.get
transparent inline def option(s: S): Option[s.St] = Some(s.get)
transparent inline def block(s: S, t: S): s.St = { val u = t.get; s.get }
transparent inline def both(s: S, t: S): (s.St, t.St) = (s.get, t.get)

// The type variable of the argument is open until the member is resolved.
@main def openinlinecalls(): Unit =
  println(name(open(of(Do()))))
  println(name(open(bounded(Do())).v))
  val v = open(of(Do()))
  println(name(v))
  println(name(v.v))
  // Not where the argument has a type argument inferred before.
  println(name(open(of(Some(1)))))
  println(name(open(of(if v == null then Some(1) else Some(2)))))
  println(name(open(of(Option(1)))))
  // Nor where it contains a method with parameters, a class or an import.
  println(name(open(of(H().h(x => x)))))
  println(name(open(of(new Do {}))))
  println(name(open(of({ import N.*; Do() }))))
  println(name(open(of({ def x = Do(); x }))))
  // The type of the class's own member, not that of the inherited one.
  println(name(open(Own(Do()))))
  println(name(open(Inherited(Do()))))
  println(name(open(Value(Do()))))
  println(name(block(Own(Do()), of(1))))
  println(name(both(Own(Do()), of(1))._1))
  println(name(option(of(Do()))))
