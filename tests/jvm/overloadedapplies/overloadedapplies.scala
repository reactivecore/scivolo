object Spec {
  class R { def apply(s: String): String = "apply " + s }
  def g(o: Any): String = "method " + o
  def g: R = new R
}

object Vararg {
  class R { def apply(s: String*): String = "apply " + s.size }
  def g(o: String): String = "method " + o
  def g: R = new R
}

object GapD {
  trait Ops[K] { def apply(key: K): String = "apply" }
  class D
  class H[K, V](val by: String) extends Ops[K]
  object O {
    def a[K, V]: H[K, V] = new H[K, V]("plain")
    def a(d: D): H[Int, Int] = new H[Int, Int]("method")
  }
}

object GapE {
  class D
  class H[K, V](val by: String) { def apply(key: K): String = "apply" }
  class O
  object O {
    def a[K, V]: H[K, V] = new H[K, V]("plain")
    def a[K, V](d: D): H[K, V] = new H[K, V]("method")
  }
}

object Frames {
  type Pipe[F[_], A] = List[A] => List[A]
  def defrag[F[_]]: Pipe[F, Int] = defrag(10L)
  def defrag[F[_]](max: Long): Pipe[F, Int] = _.filter(_ < max)
}

object OfValues {
  class Self { val apply: Self = this }
  def self(s: String): String = "method " + s
  def self: Self = new Self
  class R { def apply: Int => String = i => "value " + i; def apply(s: String): String = "apply " + s }
  def r(s: Any): String = "method " + s
  def r: R = new R
}

class Plain { def apply(s: String): String = "apply " + s }
class Two { def apply(s: String): String = "apply " + s; def apply(n: Int): String = s"apply int $n" }
class Bounded { def apply[A <: CharSequence](a: A): String = "bounded " + a }
class Check[T](val f: T => String)
class Matcher[T] { def apply(c: Check[T]): String = "matcher apply"; val name = "matcher" }
class Cases {
  def d: Plain = new Plain
  def d(s: String, n: Int = 1): String = s"default $s $n"
  def two: Two = new Two
  def two(o: Any): String = s"method $o"
  def b: Bounded = new Bounded
  def b(o: Any): String = s"method $o"
  def bs: Bounded = new Bounded
  def bs(s: String): String = s"method $s"
  val v: Int => String = n => s"value $n"
  def v(s: Any): String = s"method $s"
  def named: Plain = new Plain
  def named(t: String): String = s"method $t"
  def lam: (Int => Int) => String = f => s"function ${f(1)}"
  def lam(s: String): String = s"method $s"
  def poly[T]: Matcher[T] = new Matcher[T]
  def poly[T](c: T): String = s"method $c"
}
@main def overloadedapplies(): Unit =
  val c = new Cases
  println(c.d("a"))
  println(c.d("a", 2))
  println(c.two("a"))
  println(c.two(1))
  println(c.two(1.5))
  println(c.b("a"))
  println(c.b(1))
  println(c.bs("a"))
  println(c.v(1))
  println(c.v("a"))
  println(c.named(s = "a"))
  println(c.named(t = "a"))
  println(c.lam(x => x + 1))
  println(c.lam("a"))
  println(c.poly[Int].name)
  println(c.poly(3))
  println(Spec.g("a"))
  println(Vararg.g("a"))
  println(GapD.O.a(new GapD.D).by)
  println(GapE.O.a(new GapE.D).by)
  println(Frames.defrag[Option](5L)(List(1, 9)))
  println(OfValues.self("a"))
  println(OfValues.r(1))
  println(OfValues.r("a"))
