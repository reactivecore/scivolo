trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" } }

class S[O] { type St }
type W[T, O] = S[O] { type St = T }
class In[T]

def of[T, O](t: T, o: O): W[T, O] = new S[O] { type St = T }
def q(s: S[Int]): In[s.St] = new In[s.St]
def g[T](s: In[T])(using n: N[T]): String = n.n

@main def cyclicbranchgivens(): Unit =
  println(g(if true then q(of(true, 1)) else q(of(true, 1))))
