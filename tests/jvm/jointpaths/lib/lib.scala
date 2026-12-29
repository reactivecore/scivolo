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
object c extends A { type T = String; val in: A { type T = Int } = new A { type T = Int; val in = c } }
class M extends A, Q { type T = Boolean; val in: c.type = c }
val both: A & Q = new M

def d1(a: A): In[a.in.T] = In()
def d2(a: A): In[a.in.in.T] = In()
