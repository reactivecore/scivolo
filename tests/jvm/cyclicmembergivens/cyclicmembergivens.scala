/** Givens for a type member that stands for an open type variable, on which dotty overflows (upstream bug 204). */
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo {
  given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }
  given list: [T] => (e: N[T]) => N[List[T]] = new N[List[T]] { def n = "List " + e.n }
}
class S[+O] { type St }
type W[T, +O] = S[O] { type St = T }
class In[T]
def of[T, O](t: T, o: O): W[T, O] = new S[O] { type St = T }
def f(s: S[Int]): W[s.St, Int] = new S[Int] { type St = s.St }
def q(s: S[Int]): In[s.St] = In()
def ql(s: S[Int]): In[List[s.St]] = In()
def g[T, O](s: W[T, O])(using n: N[T]): String = n.n
def id[T](s: In[T])(using n: N[T]): String = n.n
@main def cyclicmembergivens(): Unit = {
  println(g(f(of(true, 1))))
  println(id(q(of(true, 1))))
  println(id(ql(of(true, 1))))
  println(id(q(identity(of(true, 1)))))
  println(id(q(of[Boolean, Int](true, 1))))
}
