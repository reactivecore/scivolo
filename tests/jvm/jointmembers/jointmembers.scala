/** Paths through a member both sides of an intersection have, one side as `def in: c.type`, in
  * parameters, type parameters, self types, refinements and aliases, and long paths through objects
  * that name each other.
  */
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo {
  given int: N[Int] = new N[Int] { def n = "Int" }
  given str: N[String] = new N[String] { def n = "String" }
}
class In[T]
def show[T](i: In[T])(using n: N[T]): String = n.n

trait A { type T; val in: A }
trait Q { val in: c.type }
trait D { def in: c.type }
object c extends A { type T = String; val in: A { type T = Int } = new A { type T = Int; val in = c } }
class M extends A, Q, D { type T = Boolean; val in: c.type = c; def z = 1 }

def d1(a: A): In[a.in.T] = In()
def d2(a: A): In[a.in.in.T] = In()
def bound[X <: A & Q](x: X): String = show(d1(x)) + show(d2(x))
def boundDef[X <: D & A](x: X): String = show(d1(x)) + show(d2(x))
type AQ = A & Q
def refined(x: AQ { def z: Int }): String = show(d1(x)) + show(d2(x))
def nested[Z <: AQ, X <: Z](x: X): String = show(d1(x)) + show(d2(x))

trait Self1 extends A { self: Q => def s: String = show(d1(this)) + show(d2(this)) }
trait Self2 { self: D & A => def s: String = show(d1(self)) + show(d2(self)) }
class C1 extends Self1, Q { type T = Boolean; val in: c.type = c }
class C2 extends M, Self2

/** Objects that name each other, and a path whose steps must not each resolve the ones before twice. */
object ping extends A { type T = Int; val in: pong.type = pong }
object pong extends A { type T = String; val in: ping.type = ping }
def deep(x: A): In[x.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.in.T] = In()

@main def jointmembers(): Unit = {
  val m = new M
  val x: D & A = m
  val y: A & D = m
  println(show(d1(x)) + show(d2(x)) + show(d1(y)) + show(d2(y)))
  println(bound(m) + boundDef(m) + refined(m) + nested(m))
  println((new C1).s + (new C2).s)
  println(show(deep(ping)) + show(deep(pong)))
}
