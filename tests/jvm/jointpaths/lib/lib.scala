package lib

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
class M extends A, Q, D { type T = Boolean; val in: c.type = c }
val both: A & Q = new M
val method: D & A = new M

def d1(a: A): In[a.in.T] = In()
def d2(a: A): In[a.in.in.T] = In()

/** The intersection as the bound of type parameters and as a self type. */
class Bounded[X <: A & Q](val x: X) { def s: String = show(d1(x)) + show(d2(x)) }
trait Self extends A { self: Q => def s: In[this.in.in.T] = In() }
class SelfM extends Self, Q { type T = Boolean; val in: c.type = c }

/** Opaque types that override abstract ones keep their bounds. */
trait Abstract { type T; val v: T; def same(t: T): T = t }
object Bound extends Abstract { opaque type T <: Int = Int; val v: T = 3 }
trait Mid extends Abstract { opaque type T <: Int = Int; val v: T = 5 }
class MidC extends Mid
