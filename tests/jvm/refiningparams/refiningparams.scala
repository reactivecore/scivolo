/** Type members that a parameter's refinement makes an alias of a type parameter. */
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo { given int: N[Int] = mk("Int"); given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n) }
def nm[T](t: T)(using n: N[T]): String = n.n
trait T1 { type R; val r: R }
trait TC[T] { type Self; def to(t: T): Self }
def one[X](x: X): T1 { type R = X } = new T1 { type R = X; val r = x }

def u[X](p: T1 { type R = List[X] })(x: X): p.R = x :: p.r
def same[X](p: T1 { type R = X })(q: p.R)(using n: N[p.R]): String = s"${n.n} $q"
def mapped[X](p: T1 { type R = X })(f: p.R => X): X = f(p.r)
def seq[X](p: T1 { type R = X })(xs: p.R*): Seq[p.R] = xs
def local[X](p: T1 { type R = X }): p.R = { def k(z: p.R): p.R = z; k(p.r) }
extension [X](p: T1 { type R = X }) def and(q: p.R): List[p.R] = List(q, p.r)
def self[S](x: S)(using tc: TC[S] { type Self = Int }): tc.Self = tc.to(x)

@main def refiningparams(): Unit =
  println(u(new T1 { type R = List[Int]; val r = List(1) })(2))
  println(nm(u(one(List(1)))(2)))
  println(same(one(1))(2))
  println(mapped(one(3))(_ * 2))
  println(seq(one(1))(2, 3).sum)
  println(nm(local(one(3))))
  println(one(3).and(4))
  given tc: (TC[String] { type Self = Int }) = new TC[String] { type Self = Int; def to(s: String) = s.length }
  println(nm(self("abc")))
