package membergivens
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo {
  given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }
  given list: [T] => (e: N[T]) => N[List[T]] = new N[List[T]] { def n = "List " + e.n }
}
class S[+O] { type St; def in: In[St] = null; def opt: Option[St] = None }
type W[T, +O] = S[O] { type St = T }
type PB = S[Int] { type St = Boolean }
type W2[T] = W[T, Int]
class SB extends S[Int] { type St = Boolean }
class In[T](val x: T)
class Nest[T] { type P = S[Int] { type St = T } }
def of[T, O](t: T, o: O): W[T, O] = new S[O] { type St = T }
def of2[T](t: T): W2[T] = new S[Int] { type St = T }
def of3[T](t: T): S[Int] { type St = T } = new S[Int] { type St = T }
def ofP(x: Int): PB = new S[Int] { type St = Boolean }
def f(s: S[Int]): W[s.St, Int] = new S[Int] { type St = s.St }
def f3(s: S[Int]): S[Int] { type St = s.St } = new S[Int] { type St = s.St }
def fl(s: S[Int]): W[List[s.St], Int] = new S[Int] { type St = List[s.St] }
def two(s: S[Int], t: S[Int]): In[(s.St, t.St)] = null
def two2(s: S[Int], t: S[Int]): (In[s.St], In[t.St]) = null
def q(s: S[Int]): In[s.St] = null
def ql(s: S[Int]): In[List[s.St]] = null
def g[T, O](s: W[T, O])(using n: N[T]): String = n.n
def id4[T](s: In[T])(using n: N[T]): String = n.n
def id5[T](s: In[List[T]])(using n: N[T]): String = n.n
def pr[A, B](p: (In[A], In[B]))(using a: N[A], b: N[B]): String = a.n + b.n
def tag[T](s: In[T])(using t: scala.reflect.ClassTag[T]): String = t.toString
def ov(s: In[Boolean]): String = "ov Boolean"
def ov(s: In[?])(using DummyImplicit): String = "ov any"
def ord[T](s: In[T])(using o: Ordering[T]): String = o.getClass.getName
def both[T](s: In[T], t: In[T])(using n: N[T]): String = n.n
extension [T](s: In[T]) def ext(using n: N[T]): String = n.n
