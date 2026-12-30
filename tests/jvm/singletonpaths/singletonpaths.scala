/** Paths through members typed as another object's singleton, as `a.in.in.in.T` with `val in: c.type`. */
import scala.compiletime.summonInline
import scala.compiletime.testing.typeChecks

trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo {
  given int: N[Int] = mk("Int")
  given str: N[String] = mk("String")
  given bool: N[Boolean] = mk("Boolean")
}

trait A { type T; val in: A; def t: T }
class In[T]
def d1(a: A): In[a.in.T] = In()
def d2(a: A): In[a.in.in.T] = In()
def d3(a: A): In[a.in.in.in.T] = In()
def fun(a: A): a.in.in.in.T => Int = _ => 1
def third(a: A): a.in.in.in.T = a.in.in.in.t
transparent inline def inlined(a: A): In[a.in.in.in.T] = In()
inline def summoned(a: A): String = summonInline[N[a.in.in.in.T]].n

def show[T](i: In[T])(using n: N[T]): String = n.n
def arg[X, Y](f: X => Y)(using n: N[X]): String = n.n

object c extends A {
  type T = String
  def t = "c"
  val in: A { type T = Int } = new A { type T = Int; def t = 7; val in = c }
}
class L extends A {
  type T = Boolean
  def t = true
  val in: A { type T = List[Int]; val in: c.type } =
    new A { type T = List[Int]; def t = List(1); val in: c.type = c }
}

/** The singleton through an intersection, neither side of which has the other's member. */
trait Q { val in: c.type }
class M extends A, Q { type T = Boolean; def t = true; val in: c.type = c }

/** The singleton as an alias, an abstract type and a type parameter's bound. */
trait K extends A { type H <: c.type; type T = Boolean; def t = true; val in: H }
def bounded[X <: c.type](x: X): String = show(d1(x))

/** An overriding value of a singleton type. */
class Box { val a: A = c; def d3: In[a.in.in.in.T] = In() }

@main def singletonpaths(): Unit = {
  val l = new L
  println(List(show(d1(l)), show(d2(l)), show(d3(l)), arg(fun(l))))
  println(List(show(inlined(l)), summoned(l)))
  val i: In[Int] = d3(l)
  println(third(l) + 1)
  println(l.in.in.in.t + 1)
  println(typeChecks("val s: In[String] = d3(l)"))
  summon[l.in.in.type =:= c.type]

  val m: A & Q = new M
  println(List(show(d1(m)), show(d2(m))))
  type E = c.type
  val e: E = c
  val k: K = new K { type H = c.type; val in: H = c }
  println(List(show(d1(e)), show(d1(k)), show(d2(k)), bounded(c)))
  val b = new Box { override val a: l.type = l }
  println(show(b.d3))
}
