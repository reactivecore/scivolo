package lib

trait T1 { type F[_] <: Iterable[?] }
object O1 extends T1 { type F[x] = List[x] }
trait T2 { type G[_, _] }
object O2 extends T2 { type G[a, b] = Map[a, b] }
trait Tc { type F[_] }
object Oc extends Tc { type F[x] = x => Int }

class Box(val n: Int) extends AnyVal

object Api {
  def a10(t: T1 { type F[x] = List[x] })(x: t.F[Int]): Int = x.head
  def boxed(t: T1 { type F[x] = List[x] })(x: t.F[Box]): Int = x.head.n
  def byName(t: T1 { type F[x] = List[x] })(x: => t.F[Int]): Int = x.head + x.size
  def nested(t: T1 { type F[x] = List[x] })(x: t.F[t.F[Int]]): Int = x.head.head
  def two(t: T2 { type G[a, b] = Map[a, b] })(x: t.G[String, Int]): Int = x("a")
  def contra(t: Tc { type F[x] = x => Int })(f: t.F[String]): Int = f("abc")
  def deep(t: T1 { type F[x] = List[x] })(x: t.F[t.F[t.F[t.F[t.F[t.F[t.F[t.F[t.F[t.F[Int]]]]]]]]]]): Int =
    x.head.head.head.head.head.head.head.head.head.head
}
