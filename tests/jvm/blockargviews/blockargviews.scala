// Overloaded calls whose arguments are blocks or matches, retried with a view on the qualifier
// after no alternative applies: the arguments are typed once and kept.
import scala.language.implicitConversions

def side(n: Int): Int =
  println(s"side $n")
  n

class R:
  def f(l: Long): String = s"long $l"
  def k(d: Double): String = s"double $d"
  def by(x: => Int): String = { println("by start"); s"by ${x + x}" }

class Q:
  def f(s: String): String = s"str $s"
  def f(b: Boolean): String = s"bool $b"
  def k(s: String): String = s"str $s"
  def k(b: Boolean): String = s"bool $b"
  def by(s: String): String = s"str $s"
  def by(b: Boolean): String = s"bool $b"

given Conversion[Q, R] = _ => R()

def returned(q: Q): String =
  q.f({ if side(0) == 0 then return "returned"; 7 })

@main def blockargviews(): Unit =
  val big = BigInt(3)
  println(1 + { val x = 5; x * big })
  println(2 * { def twice(b: BigInt) = b * 2; twice(big) })
  println(1 + { val x = side(4); 1 + { val y = side(x); y * big } })
  println(3 - (big match { case b if b > 2 => b; case _ => BigInt(0) }))
  println(1 + { val x = 2; x * 3 })
  println(1L * { class K(val v: BigInt); K(big).v })
  println({ println("qualifier"); 1 } + { println("argument"); side(2) * big })
  println(1 + (try { side(1); big } finally println("finally")))
  val q = Q()
  println(q.f({ val a = 1; 3 }))
  println(q.f({ val a = 'c'; a }))
  println(q.k({ val a = 1; a * 2 }))
  println(q.by({ val z = side(4); z }))
  println(q.f({ class K(val v: Int); val k = K(4); k.v }))
  println(returned(q))
