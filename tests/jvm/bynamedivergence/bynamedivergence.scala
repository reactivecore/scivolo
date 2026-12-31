trait N[+T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
class Q
class Co[+T]
object N { given g0: N[Q] = mk("g0") }
object Imp { implicit def g1[A](implicit e0: => N[A]): N[Co[A]] = mk("g1(" + e0.n + ")") }
def idl[T](x: List[T])(using n: N[T]): String = n.n

@main def bynamedivergence(): Unit =
  import Imp.g1
  println(idl(Nil))
  println(idl(List(Q())))
  println(idl(List(Co[Q]())))
