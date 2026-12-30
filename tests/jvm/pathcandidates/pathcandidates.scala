// A given reached by two paths to the same object, and a conversion beside an inherited transparent
// inline one that expands to an error.
trait N[T] { def n: String }
object N { given low: [T] => N[T] = new N[T] { def n = "low" } }
trait A { class T; val in: A }
object c extends A { given N[T] = new N[T] { def n = "c.T" }; val in: c.type = c }
class L extends A { val in: A { val in: c.type } = new A { val in: c.type = c } }
class In[T]

def show[T](i: In[T])(using n: N[T]) = n.n
def inner(a: A): In[a.in.in.T] = In()

class S(val s: String)
trait LowS { transparent inline given low: [A] => Conversion[A, S] = compiletime.error("no") }
object S extends LowS { given long: Conversion[Long, S] = x => S("long" + x) }

object pathcandidates {
  def main(args: Array[String]): Unit = {
    val l = new L
    println(show(inner(l)))
    val s: S = 1L
    println(s.s)
  }
}
