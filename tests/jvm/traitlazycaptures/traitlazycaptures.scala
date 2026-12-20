// Lazy values and objects of local traits that use values of the enclosing method (#1137). dotty computes them at
// each use (docs/upstream-bugs.md, 101); the expected output computes each once.
import scala.annotation.threadUnsafe

object traitLazy {
  def traitLazy(a: Int): Int = {
    def f(i: Int): Int = i * 10 + a
    trait Q { lazy val u: Int = { def g(y: Int): Int = f(y) + a; g(1) }; val t: Int = List(1).map(i => { class X { def h = a + i }; new X().h }).sum }
    class K extends Q
    val k = new K()
    k.u + k.t
  }

  def main(args: Array[String]): Unit = println(traitLazy(4))
}

object basic {
  def one(a: Int): Int = {
    trait Q { lazy val u: Int = { println("u"); a + 1 }; lazy val w: Int = { val x = u * a; x + u } }
    class K extends Q
    val k = new K(); k.w + k.u + (new Q {}).w
  }
  def main(args: Array[String]): Unit = println(one(4))
}

object nested {
  def one(a: Int, b: Int): String = {
    trait Q {
      lazy val p: Int = a * 100
      trait R { lazy val r: String = s"$a/$b/$p"; lazy val only: Int = b }
      def mk: R = new R {}
      class C extends R { lazy val c: String = r + only }
    }
    class K extends Q
    val k = new K()
    val c = new k.C()
    k.mk.r + " " + c.c
  }
  def main(args: Array[String]): Unit = println(one(4, 5))
}

object two {
  def one(a: Int, b: String, d: Long): String = {
    trait P { lazy val p: String = s"$b-$a"; def pm: Int = a }
    trait Q { lazy val q: String = s"$d-$b"; lazy val o: String = "Q" + a }
    trait S extends Q { override lazy val o: String = super.toString.length.min(0).toString + b + a }
    class K extends P with Q
    class L(x: Int) extends Q with P { def all = p + q + o + x }
    class M extends L(a) with S
    val k = new K()
    s"${k.p} ${k.q} ${k.o} ${k.pm} ${new L(3).all} ${new M().all} ${new M().o}"
  }
  def main(args: Array[String]): Unit = println(one(1, "b", 9L))
}

object objects {
  def one(a: Int, b: Int): String = {
    trait Q {
      object O { val v = a * 2; def f(i: Int) = b + i; lazy val z = a + b + v }
      lazy val u: Int = O.f(a) + O.z
      case class D(i: Int) { def s = i + b }
      object E { lazy val e = D(a).s }
    }
    class K extends Q
    val k = new K()
    s"${k.u} ${k.O.v} ${k.E.e}"
  }
  def main(args: Array[String]): Unit = println(one(4, 5))
}

object unsafe {
  def one(a: Int, s: String): String = {
    trait Q { @threadUnsafe lazy val u: Int = { println("u"); a + 1 }; @threadUnsafe lazy val w: String = s + u; @volatile lazy val v: String = w + s }
    class K extends Q
    val k = new K(); k.w + k.u + k.w + k.v
  }
  def main(args: Array[String]): Unit = println(one(4, "s"))
}

object byName {
  def one(a: => Int, f: => String): String = {
    trait Q { lazy val u: Int = a + a; lazy val w: String = { val g = () => f + u; g() + g() } }
    class K extends Q
    val k = new K(); s"${k.u} ${k.w} ${k.u}"
  }
  def main(args: Array[String]): Unit = { var n = 0; println(one({ n += 1; n }, { n += 10; "f" + n })); println(n) }
}

object vars {
  def one(a: Int): String = {
    var c = a; var s = "x"; var l = 1L
    lazy val lz = { c += 100; c }
    trait Q { lazy val u: Int = { c += 1; s += c; c }; lazy val w: String = { List(1, 2).foreach(i => l += i + u); s + l }; lazy val y: Int = lz + a }
    class K extends Q
    val k = new K(); val r = k.w
    s"$r ${k.u} $c $s $l ${k.y} ${k.y} $c"
  }
  def main(args: Array[String]): Unit = println(one(4))
}

object threads {
  def one(a: Int): String = {
    val n = new java.util.concurrent.atomic.AtomicInteger()
    trait Q { lazy val u: Int = { Thread.sleep(50); n.incrementAndGet(); a + 1 } }
    class K extends Q
    val k = new K()
    val sum = new java.util.concurrent.atomic.AtomicInteger()
    val ts = (1 to 4).map { _ => val t = new Thread(() => { sum.addAndGet(k.u); () }); t.start(); t }
    ts.foreach(_.join())
    s"$n $sum"
  }
  def main(args: Array[String]): Unit = println(one(4))
}

object more {
  class Boom extends Exception("boom")
  def generic[T](a: T, b: Int): String = {
    trait Q { lazy val u: List[T] = List(a, a); lazy val w: (T, Int) = (u.head, b); protected lazy val pr: Int = b + 1; def get = pr }
    class K extends Q
    val k = new K(); s"${k.u} ${k.w} ${k.get}"
  }
  def priv(b: Int): Int = {
    trait Q { private lazy val h: Int = b * 2; def get = h + b; lazy val v: Int = { def f(i: Int): Int = if i == 0 then h else f(i - 1) + b; f(3) } }
    class K extends Q; class L extends K with Q { private val h = 1 }
    new K().get + new L().v
  }
  def rec(b: Int): Int = {
    trait Q { def n: Int; lazy val v: Int = if n == 0 then b else new K(n - 1).v + b }
    class K(val n: Int) extends Q
    new K(3).v
  }
  def retry(b: Int): String = {
    var t = 0
    trait Q { lazy val v: Int = { t += 1; if t < 3 then throw new Boom; b + t } }
    object K extends Q
    def go: Int = try K.v catch { case _: Boom => go }
    s"$go $t"
  }
  def abs(b: Int): Int = {
    trait Z { def z: Int }
    trait Q extends Z { lazy val z: Int = b }
    trait R extends Q { override lazy val z: Int = b + 10 }
    class K extends Q; class L extends K with R
    (new K: Z).z + (new L: Z).z * 100
  }
  def inCtor(b: Int): Int = {
    trait Q { lazy val z: Int = b; val e: Int = z + 1 }
    class K(i: Int) extends Q { val y = { def g = z + i; g }; def this() = this(b) }
    val k = new K(); k.e * 10 + k.y
  }
  class Out(x: Int) { def m(b: Int): Int = { trait Q { lazy val z: Int = { def f = x + b; List(1).map(_ + f + x).sum } }; new Q {}.z } }
  def main(args: Array[String]): Unit = {
    println(generic("a", 2)); println(priv(3)); println(rec(2)); println(retry(5)); println(abs(1)); println(inCtor(7)); println(new Out(2).m(3))
  }
}

object twice {
  def captured(a: Int): Int = {
    trait Q { lazy val u: Int = { println("captured"); a } }
    class K extends Q
    val k = new K()
    k.u + k.u
  }
  def plain(): Int = {
    trait Q { lazy val u: Int = { println("plain"); 1 } }
    class K extends Q
    val k = new K()
    k.u + k.u
  }
  def same(a: Int): Boolean = {
    trait Q { object O { def f = a } }
    class K extends Q
    val k = new K()
    k.O eq k.O
  }
  def main(args: Array[String]): Unit = { println(captured(1)); println(plain()); println(same(1)) }
}

object bridged {
  trait G[T] { def g: T }
  def one(a: Int, s: String): String = {
    trait Q extends G[Int] { lazy val g: Int = a }
    trait R extends G[String] { lazy val g: String = s + a }
    class K extends Q
    val gs = List[G[?]](new K(), new R {})
    s"${(new K(): G[Int]).g} ${gs.map(_.g)}"
  }
  def main(args: Array[String]): Unit = println(one(1, "s"))
}

object units {
  def one(a: Int): String = {
    trait Q { lazy val g: Unit = { println("g" + a); () } }
    class K extends Q
    val k = new K()
    s"${k.g} ${k.g}"
  }
  def main(args: Array[String]): Unit = println(one(1))
}

object overridden {
  def one(a: Int): Int = {
    trait Q { lazy val z: Int = a; def s: Int = z }
    class K extends Q { override lazy val z: Int = 100 }
    new K().s + (new Q {}).s
  }
  def main(args: Array[String]): Unit = println(one(1))
}

object traitlazycaptures {
  def main(args: Array[String]): Unit = {
    traitLazy.main(args)
    basic.main(args)
    nested.main(args)
    two.main(args)
    objects.main(args)
    unsafe.main(args)
    byName.main(args)
    vars.main(args)
    threads.main(args)
    more.main(args)
    twice.main(args)
    bridged.main(args)
    units.main(args)
    overridden.main(args)
  }
}
