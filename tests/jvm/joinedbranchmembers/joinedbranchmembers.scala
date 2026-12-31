/** Type members of a value that is one of two branches, of the same type or of different ones. */
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
class An; class Cat extends An
object N extends Lo {
  given int: N[Int] = mk("Int")
  given an: N[An] = mk("An")
  given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n)
}
class S { type St; def get: St = null.asInstanceOf[St] }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
class In[T] { def is[U >: T <: T](using e: U =:= Int): String = "is Int" }
def q(s: S): In[s.St] = In()
def ql(s: S): In[List[s.St]] = In()
def get(s: S): s.St = s.get
def id[T](t: T): T = t
class V[T](val v: T)
def vm[T](v: V[T])(using n: N[T]): String = n.n
def d(s: S)(using n: N[s.St]): String = n.n
def g[T](i: In[T])(using n: N[T]): String = n.n
def nm[T](t: T)(using n: N[T]): String = n.n

class K[+O] { type St }
type Y[T, +O] = K[O] { type St = T }
def oy[T, O](t: T, o: O): Y[T, O] = new K[O] { type St = T }
def qk[O](s: K[O]): In[s.St] = In()

@main def joinedbranchmembers(): Unit =
  val b = true
  println(d(if b then of(1) else of(2)))
  println(d(b match { case true => of(new Cat); case _ => of(new An) }))
  println(g(q(if b then of(1) else of(1))))
  println(g(ql(if b then of(1) else of(1))))
  println(q(if b then of(1) else of(2)).is)
  println(nm(get(if b then of(1) else of(2))))
  val x = q(if b then of(1) else of(2))
  println(g(x))
  val y = if b then get(if b then of(1) else of(2)) else get(of(1))
  println(nm(y))
  val v = V(get(if b then of(1) else of(1)))
  println(vm(v))
  val vl = V(List(get(if b then of(new An) else of(new Cat))))
  println(vm(vl))
  val z = qk(if b then oy(1, 1) else oy(1, 1))
  println(g(z))
