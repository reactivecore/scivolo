// Lazy values and objects of local traits that use values of the enclosing method, each computed once (#1137);
// Scala Native computes them at each use (docs/upstream-bugs.md, 101).
object traitlazies {
  def once(a: Int): Int = {
    trait Q { lazy val u: Int = { println("computed"); a }; object O { println("O"); def f = u + a } }
    class K extends Q
    val k = new K()
    println(k.O eq k.O)
    k.u + k.u + k.O.f
  }

  trait G[T] { def g: T }

  def generic(a: Int, s: String): String = {
    trait P { lazy val n: Int = a }
    trait Q extends P with G[String] { lazy val g: String = { println("g"); s + n } }
    def anonymous(i: Int): G[String] = new Q { def m = i }
    val q = anonymous(1)
    q.g + q.g
  }

  def main(args: Array[String]): Unit = {
    println(once(3))
    println(generic(4, "s"))
  }
}
