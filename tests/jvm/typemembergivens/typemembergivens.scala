/** Searches whose type is a type member of an argument: which given, overload and class tag they find. */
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

class Dep(val s: S[Int]) { def m: In[s.St] = null }
def mk(s: S[Int]): Dep { val s: S[Int] } = Dep(s)
@main def typemembergivens(): Unit = {
  println("1 " + g(f(of2(true))))
  println("2 " + g(f(of3(true))))
  println("3 " + g(f(ofP(1))))
  println("4 " + g(f(SB())))
  println("5 " + g(f3(of(true, 1))))
  println("6 " + g(f3(of3(true))))
  println("7 " + g(fl(of(true, 1))))
  println("8 " + id5(ql(of(true, 1))))
  println("9 " + id4(ql(of(true, 1))))
  println("10 " + id4(two(of(true, 1), of(true, 1))))
  println("11 " + pr(two2(of(true, 1), of2(true))))
  println("12 " + ov(q(of(true, 1))))
  println("13 " + ov(q(of2(true))))
  println("14 " + ov(q(SB())))
  println("15 " + ord(q(of[Boolean, Int](true, 1))))
  println("16 " + tag(q(of[Boolean, Int](true, 1))))
  println("17 " + id4(of(true, 1).in))
  println("18 " + id4(f(of(true, 1)).in))
  println("19 " + q(of(true, 1)).ext)
  println("20 " + q(of2(true)).ext)
  println("22 " + id4[Boolean](q(of(true, 1))))
  println("25 " + List(of(true, 1)).map(x => id4(q(x))))
  val n: Nest[Boolean] = Nest()
  val p: n.P = new S[Int] { type St = Boolean }
  println("26 " + g(f(p)))
  println("27 " + id4(q(null: n.P)))
  println("28 " + id4(q(identity(of(true, 1)))))
  val r = q(of(true, 1))
  println("29 " + id4(r) + r.ext)
  def loc[T](t: T) = id4(q(of(t, 1)))
  println("30 " + loc(true))
  println("32 " + mk(of(true, 1)).m.ext)
}
def args0 = true
