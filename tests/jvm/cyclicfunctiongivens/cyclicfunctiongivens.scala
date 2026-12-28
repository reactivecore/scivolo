/** Givens for a type member that stands for an open type variable, as the result of a function or as its
  * parameter and result, on which dotty overflows (upstream bug 204).
  */
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" } }
class S { type St }
type W[T] = S { type St = T }
class In[T]
def of[T](t: T): W[T] = new S { type St = T }
def fr(s: S): (Int => In[s.St]) = _ => In()
def fb(s: S): (s.St => s.St) = x => x
def gi[A, B](f: A => In[B])(using n: N[B]): String = n.n
def gb[A](f: A => A)(using n: N[A]): String = n.n
@main def cyclicfunctiongivens(): Unit = {
  println(gi(fr(of(true))))
  println(gb(fb(of(true))))
  println(gi(fr(of[Boolean](true))))
  println(gb(fb(of[Boolean](true))))
}
