package lib

trait T3 { type E; type F[_] }
object O3 extends T3 { type E = String; type F[x] = Map[x, String] }
trait T4 { type F[_] }
object O4 extends T4 { type F[x] = Map[x, ?] }
trait Box { type E; type L; def elems: L }
class IntBox(xs: List[Int]) extends Box { type E = Int; type L = List[E]; def elems: L = xs }

object Api {
  def self(t: T3 { type F[x] = Map[x, E] })(x: t.F[Int]): Int = x.size
  def size(t: T4 { type F[x] = Map[x, ?] })(x: t.F[Int]): Int = x.size
  def first(b: Box { type L = List[E] }): Option[b.E] = b.elems.headOption
  def one(b: Box { type L = List[E] })(e: b.E): List[b.E] = List(e)
}
