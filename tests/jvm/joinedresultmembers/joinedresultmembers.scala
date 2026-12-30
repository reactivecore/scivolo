/** Joins of two results that are type members of the arguments. */
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo {
  given bool: N[Boolean] = mk("Boolean")
  given str: N[String] = mk("String")
  given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n)
}
trait G[A] { type R; def to(a: A): R }
type Aux[A, B] = G[A] { type R = B }
class In[T]
def cst[A, B](b: B): Aux[A, B] = new G[A] { type R = B; def to(a: A) = b }
def rf[A, B](f: A => B): G[A] { type R = B } = new G[A] { type R = B; def to(a: A) = f(a) }
def run[A](g: G[A], a: A): g.R = g.to(a)
def in[A](g: G[A], a: A): In[g.R] = new In
def pick[X](a: X, b: X): X = b
def id[T](t: T): T = t
def nm[T](t: T)(using n: N[T]): String = n.n
def g[T](t: In[T])(using n: N[T]): String = n.n
object IntG extends G[Int] { type R = Boolean; def to(a: Int) = a > 1 }
object IntI extends G[Int] { type R = Int; def to(a: Int) = a }

@main def joinedresultmembers(): Unit =
  val d = true
  def r: IntG.R = IntG.to(1)
  def s: Boolean = true
  println(nm(run((if d then rf((x: Int) => "s") else rf((x: Int) => "s")), 1)))
  println(g(in((if d then rf((x: Int) => "s") else rf((x: Int) => "s")), 1)))
  val lambda = run(rf((x: Int) => pick(run(cst(r), 2), run(cst(r), 2))), 2)
  println(nm(lambda))
  val both = pick(run(cst(r), 2), run(cst(r), 2))
  println(nm(both))
  val mixed = pick(run(cst(r), 2), run(IntI, 2))
  println(s"${nm(mixed)} $mixed")
  val listed = List(run(cst(r), 2), run(cst(r), 2))
  println(s"${nm(listed)} $listed")
  println(nm(run(cst(pick(run(cst(r), 2), run(cst(s), 2))), 2)))
