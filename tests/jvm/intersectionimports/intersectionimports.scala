import scala.language.implicitConversions

class W(val n: Int) { def dbl = n * 2 }
trait A { def x: Int = 1; given i: Int = 7 }
trait B { given s: String = "s"; implicit val c: Char = 'c'; implicit def w(n: Int): W = new W(n) }
class C extends A, B

trait P { given g: CharSequence; def d: Long }
trait Q { given g: String; given d: Long }
class R extends P, Q { given g: String = "g"; given d: Long = 3 }

class Hidden { private given g: String = "hidden"; def own(p: Hidden & Q): String = { import p.given; summon[String] } }
class HiddenQ extends Hidden, Q { given g: String = "q"; given d: Long = 4 }

type AB = A & B

class Holder(val p: A & B) {
  import p.given
  def shown: String = summon[String] + summon[Int]
}
def bounded[T <: A & B](p: T): String = { import p.given; summon[String] }

@main def intersectionimports(): Unit =
  val p: A & B = new C
  locally { import p.*; import p.given; println(x.toString + summon[String]) }
  locally { import p._; println(summon[Char].toString + x.dbl) }
  locally { import p.s; println(summon[String]) }
  locally { import p.{s as t}; println(summon[String] + t) }
  locally { import p.given String; given Int = 9; println(summon[Int].toString + summon[String]) }
  locally { val q: AB = p; import q.given; println(summon[Int]) }
  locally { val r: P & Q = new R; import r.given; println(summon[CharSequence].toString + summon[String] + summon[Long]) }
  println(new Holder(new C).shown + bounded(new C))
  locally { val h: Hidden & Q = new HiddenQ; import h.given; println(summon[String] + h.own(h)) }
