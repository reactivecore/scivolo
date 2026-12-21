package others

type Elem[X] = X match
  case List[t] => t
  case Int => Int
class Inv[A](var a: A)
type InvOf[X] = Inv[X]
type Two[X] = (X, List[X])
trait Ops[F[_]]:
  def lift[A](a: A): F[A]
  def use[A](fa: F[A]): Int
  def all[A](as: List[A])(using F[Any] =:= F[Any]): List[Int] = as.map { a => val b: a.type = a; use(lift[b.type](b)) }
def two(xs: List[String]) = xs.map(x => { val y: x.type = x; (y, List(y)): Two[y.type] })
def el(xs: List[List[Int]]) = xs.map(x => { def h[X](a: X): Elem[X] = a.asInstanceOf[List[Any]].head.asInstanceOf[Elem[X]]; h(x) })
object L extends Ops[List]:
  def lift[A](a: A) = List(a)
  def use[A](fa: List[A]) = fa.length
def inv(xs: List[String]) = xs.map(x => new Inv[x.type](x): InvOf[x.type])
def test() =
  println(two(List("a")))
  println(el(List(List(4), List(5))).sum)
  println(L.all(List(1, 2)))
  println(inv(List("q")).head.a)
