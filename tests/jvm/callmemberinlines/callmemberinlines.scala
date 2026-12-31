/** Transparent inline calls whose result is a type member of an argument typed by an applied alias (#1579). */
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo {
  given int: N[Int] = mk("Int")
  given list: [T] => (e: N[T]) => N[List[T]] = mk("List " + e.n)
}

class S[X] { type St; def get: St = null.asInstanceOf[St] }
type W[X, T] = S[X] { type St = T }
def of[X, T](x: X, t: T): W[X, T] = new S[X] { type St = T; override def get: T = t }
def ints(l: List[Int]): W[Int, Int] = of(0, l.sum)
def mapped(f: Int => Int): W[Int, Int] = of(0, f(1))

transparent inline def member[X](s: S[X]): s.St = s.get
transparent inline def ofInt(s: S[Int]): s.St = s.get
def name[T](t: T)(using n: N[T]): String = s"${n.n}: $t"

@main def callmemberinlines(): Unit =
  println(name(member(of(0, List(1)))))
  println(name(member(of(0, 1))))
  println(member(of(0, (x: Int) => x + 1))(2))
  println(name(ofInt(ints(List(1, 2)))))
  println(name(ofInt(mapped(x => x + 1))))
  println(name(ofInt(mapped((x: Int) => { val y = List(x); y.head }))))
  println(name(ofInt(of(0, List(1)))))
