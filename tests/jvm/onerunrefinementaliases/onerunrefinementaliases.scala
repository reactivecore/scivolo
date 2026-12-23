trait T3 { type E; type F[_] }
object O3 extends T3 { type E = String; type F[x] = Map[x, String] }
trait T4 { type F[_] }
object O4 extends T4 { type F[x] = Map[x, ?] }

object onerunrefinementaliases {
  def self(t: T3 { type F[x] = Map[x, E] })(x: t.F[Int]): Int = x.size
  def size(t: T4 { type F[x] = Map[x, ?] })(x: t.F[Int]): Int = x.size

  def main(args: Array[String]): Unit = {
    println(self(O3)(Map(1 -> "x")))
    println(size(O4)(Map(1 -> "a", 2 -> 3)))
  }
}
