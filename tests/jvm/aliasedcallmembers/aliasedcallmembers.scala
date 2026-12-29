/** Givens for a type member of a call whose type is an applied alias of a refinement: the member stays
 *  a selection while the given is searched (#1579, #1609).
 */
class In[T]
class P; class Q extends P
class G[A] { type R }
type Aux[A, B] = G[A] { type R = B }
def ofG[A, B](a: A, b: B): Aux[A, B] = new G[A] { type R = B }
def qg[A](g: G[A]): In[g.R] = In()

object Contra {
  trait N[-T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  object N { given g2: [A] => N[A] = mk("g2") }
  def idIn[T](s: In[T])(using n: N[T]): String = n.n

  object Local {
    implicit def g0[F[_]]: N[F[Q]] = mk("g0")
    def run: String = {
      val g = ofG(1, "a")
      s"${idIn(qg(ofG(1, "a")))} ${idIn(qg(g))} ${idIn(In[String]())} ${idIn(qg(ofG(1, List(1))))}"
    }
  }
}

object Covariant {
  trait N[+T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  object In1 { given g1: [A] => N[In[? <: A]] = mk("g1") }
  object N { implicit def g2[A]: N[A] = mk("g2") }
  def idIn[T](s: In[T])(using n: N[T]): String = n.n

  val inq: In[? <: Q] = In[Q]()

  object Upper { import In1.given; def run: String = idIn(qg(ofG(1, inq))) }
  object Function {
    given f: [A, B] => N[A => B] = mk("f")
    def run: String = idIn(qg(ofG(1, (x: P) => 1)))
  }
}

object ScopeOfAlias {
  trait N[+T] { def n: String }
  class Box[T]
  object Box { given g1: [A] => (e0: N[A]) => N[Box[A]] { def n = "g1(" + e0.n + ")" } }
  object N { implicit def g2[A]: N[A] = new N[A] { def n = "g2" } }
  class H { type R }
  type AuxH[B] = H { type R = B }
  type Again[B] = AuxH[B]
  def ofH[B](b: B): AuxH[B] = new H { type R = B }
  def again[B](b: B): Again[B] = new H { type R = B }
  def written[B](b: B): H { type R = B } = new H { type R = B }
  def qh(h: H): In[h.R] = In()
  def idIn[T](s: In[T])(using n: N[T]): String = n.n
  val box: Box[?] = Box[Int]()
  def run: String = s"${idIn(qh(ofH(box)))} ${idIn(qh(again(box)))} ${idIn(qh(written(box)))}"
}

/** Members of calls whose type variables have each other's members as bounds. */
object Calls {
  trait N[T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  trait Lo { given low: [T] => N[T] = mk("low") }
  object N extends Lo {
    given int: N[Int] = mk("Int"); given str: N[String] = mk("String")
    given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n)
    given pair: [A, B] => (a: N[A], b: N[B]) => N[(A, B)] = mk("(" + a.n + "," + b.n + ")")
  }
  def nI[T](i: In[T])(using n: N[T]): String = n.n
  def self[A](a: A): A = a
  def step[A](g: G[A]): Aux[A, g.R] = new G[A] { type R = g.R }
  def generic: String =
    s"${nI(qg(ofG(1, 1)))} ${nI(qg(ofG(1, "a")))} ${nI(qg(self(ofG(1, "a"))))} ${nI(qg(step(ofG(1, 1))))}"

  def nested: String =
    s"${nI(qg(ofG(1, List(1))))} ${nI(qg(ofG[Int, List[Int]](1, List(1))))} ${val g = ofG(1, List(1)); nI(qg(g))}"

  class H[X] { type St }
  type Both[X, A, B] = H[X] { type St = A; type Q = B }
  def both[X, A, B](x: X, a: A, b: B): Both[X, A, B] = new H[X] { type St = A; type Q = B }
  def pair[X](s: H[X] { type Q }): In[(s.St, s.Q)] = In()
  def second[X](s: H[X] { type Q }): In[s.Q] = In()
  def seconds[X](s: H[X] { type Q }, t: H[X] { type Q }): In[(s.Q, t.Q)] = In()
  def same[T](a: In[(T, T)])(using n: N[T]): String = n.n
  def refined: String =
    s"${nI(pair(both(0, 1, "a")))} ${nI(pair(both(0, List(1), "a")))} ${nI(pair(both(0, 1, List(1))))} " +
      s"${nI(second(both(0, 1, List(1))))} ${nI(second(both(0, 1, "a")))} " +
      s"${same(seconds(both(0, 1, "a"), both(0, 1, "a")))}"

  def consumer(x: S): x.St => Unit = _ => ()
  def itself[X](x: X): X = x
  extension [A](f: A => Unit) def name(using n: N[A]): String = n.n
  def extensions: String = s"${consumer(of(1)).name} ${itself(consumer(of("a"))).name}"

  class S { type St; def get: St = null.asInstanceOf[St] }
  type W[T] = S { type St = T }
  def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
  def member(s: S): s.St = s.get
  def function(s: S): s.St => Int = _ => 1
  def applied[A, B](f: A => B, a: A)(using n: N[A], m: N[B]): String = n.n + "=>" + m.n
  def functions: String = s"${applied(function(of(1)), 2)} ${applied(function(of(1)), member(of(1)))}"
}

@main def aliasedcallmembers(): Unit =
  println(Contra.Local.run)
  println(Covariant.Upper.run)
  println(Covariant.Function.run)
  println(ScopeOfAlias.run)
  println(Calls.generic)
  println(Calls.nested)
  println(Calls.refined)
  println(Calls.extensions)
  println(Calls.functions)
