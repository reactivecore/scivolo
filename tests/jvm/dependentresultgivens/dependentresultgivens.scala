/** Givens and members for results that are type members of an argument. */
import scala.language.implicitConversions
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
class An; class Dog extends An; class Cat extends An
object N extends Lo {
  given bool: N[Boolean] = mk("Boolean")
  given int: N[Int] = mk("Int")
  given an: N[An] = mk("An")
  given dog: N[Dog] = mk("Dog")
  given cat: N[Cat] = mk("Cat")
  given fun: N[Int => Int] = mk("fun")
  given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n)
}
class G[A] { type R }
type Aux[A, B] = G[A] { type R = B }
def ofG[A, B](a: A, b: B): Aux[A, B] = new G[A] { type R = B }
class S { type St; def get: St = null.asInstanceOf[St] }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
class V[T](val v: T) extends S { type St = T; override def get: T = v }
class In[T]; class Co[+T]
def qg[A](g: G[A]): In[g.R] = In()
def g[T](s: In[T])(using n: N[T]): String = n.n
def fq(s: S): (s.St => Int) = _ => 1
def g1[A, B](f: A => B)(using n: N[A]): String = n.n
extension [A](f: A => Int)(using n: N[A]) def argument: String = n.n
extension (s: S) def gt: s.St = s.get
def nm[T](t: T)(using n: N[T]): String = n.n
def cur(s: S)(a: s.St): s.St = a
class Bx[T <: Seq[Int]](val t: T) { type U = T; def u: U = t }
def bw(b: Bx[?]): b.U = b.u
def qc(s: S): Co[s.St] = Co()
class Viewed(val x: String)
implicit def view[A](i: Co[A])(using n: N[A]): Viewed = Viewed(n.n)
def upper[A, B <: A](a: A, b: B)(using x: N[A], y: N[B]): String = x.n + " " + y.n
def second[A, B <: A](a: A, b: B)(using y: N[B]): String = y.n
def lower[A, B >: A](a: A, b: B)(using x: N[A], y: N[B]): String = x.n + " " + y.n

@main def dependentresultgivens(): Unit =
  println(g(qg(ofG(1, List(true)))))
  val f = fq(of(true))
  println(g1(f))
  println(fq(of(true)).argument)
  println(nm(V(List(true)).gt))
  println(cur(of(1))(1.asInstanceOf))
  println(bw(Bx(List(1))).map(_ + 1))
  println(qc(of(List(1))).x)
  println(upper(new Dog, new Cat))
  println(second(new Dog, new Cat))
  println(lower(new Dog, new Cat))
  println(upper(new An, new Cat))
