/** Type members that stand for a constructor of constructors, applied to classes (#1700). */
class App[F[_], A](val v: F[A])
class Pairs[F[_], G[_], A](val f: F[A], val g: G[A])
trait P[F[_[_], _]] { type G = F }
trait Q[F[_[_], _[_], _]] { type G = F; type H = G }

def app(p: P[App]): p.G[Option, Int] = App(Some(3))
def pairs(q: Q[Pairs]): q.H[List, Option, Int] = Pairs(List(1), Some(2))

@main def kindsofmembers(): Unit =
  println(app(new P[App] {}).v)
  val both = pairs(new Q[Pairs] {})
  println(s"${both.f} ${both.g}")
