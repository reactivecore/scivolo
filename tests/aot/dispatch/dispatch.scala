/** Calls through interfaces that share classes or not, and modules with and without state. */
trait A { def a(n: Int): String; def both: String = "A.both" }
trait B { def b(n: Int): String; def same: String }
trait C extends A { def c: String = "C.c " + a(3) }
trait D[T] { def apply(t: T): T; def same: String = "D.same" }

class OnlyA extends A { def a(n: Int): String = "OnlyA.a" + n }
class OnlyB extends B { def b(n: Int): String = "OnlyB.b" + n; def same: String = "OnlyB.same" }
class AB extends A with B {
  def a(n: Int): String = "AB.a" + n
  def b(n: Int): String = "AB.b" + n
  def same: String = "AB.same"
  override def both: String = "AB.both"
}
class ABCD extends AB with C with D[String] {
  def apply(t: String): String = t + t
  override def same: String = "ABCD.same"
}
class Ints extends D[Int] { def apply(t: Int): Int = t + 1 }

/** A trait on which only `Object`'s methods are called. */
trait Named
class Text(s: String) extends Named {
  override def toString: String = "Text(" + s + ")"
  override def hashCode: Int = s.length
  override def equals(other: Any): Boolean = other.isInstanceOf[Text] && other.hashCode == hashCode
}
class Plain extends Named

/** Modules without state, one of them empty. */
object Empty
object Stateless { def twice(n: Int): Int = 2 * n; def self: AnyRef = this }
object StatelessA extends A { def a(n: Int): String = "StatelessA.a" + n }

/** Modules whose construction shows. */
object Loud { println("Loud constructed"); def value: Int = 5 }
object Counter { private var n = 0; def next(): Int = { n += 1; n } }
trait Greets { println("Greets constructed") }
object Greeter extends Greets { def greet: String = "hello" }
object Failing { if (Counter.next() > 0) throw new IllegalStateException("not constructed"); def value: Int = 1 }

object dispatch {
  def callA(xs: Seq[A]): String = xs.map(x => x.a(1) + "," + x.both).mkString(" ")
  def callB(xs: Seq[B]): String = xs.map(x => x.b(2) + "," + x.same).mkString(" ")
  def callD[T](d: D[T], t: T): String = d(t).toString + "," + d.same

  def main(args: Array[String]): Unit = {
    val abcd = new ABCD
    println(callA(Seq(new OnlyA, new AB, abcd, StatelessA)))
    println(callB(Seq(new OnlyB, new AB, abcd)))
    println(callD(abcd, "x") + " " + callD(new Ints, 1) + " " + abcd.c)

    val named = Seq[Named](new Text("ab"), new Text("cd"), new Plain)
    println(named(0).toString + " " + named(0).hashCode + " " + (named(0) == named(1)) + " " + (named(0) == named(2)))
    println(named(2).toString.startsWith("Plain@"))

    println(Stateless.twice(4) + " " + (Stateless.self eq Stateless) + " " + Stateless.getClass.getName)
    println(((Empty: Any) == Empty, Empty.hashCode == Empty.hashCode, Empty.toString.takeWhile(_ != '@')))
    println(Seq[Any](Empty, Stateless, Empty).distinct.size + " " + (((): Any) == ()))

    var total = 0
    val threads = Seq.fill(4)(new Thread(() => for (_ <- 1 to 1000) Stateless.synchronized { total += 1 }))
    if (args.contains("single")) threads.foreach(_.run())
    else {
      threads.foreach(_.start())
      threads.foreach(_.join())
      val waiting = new Thread(() => Empty.synchronized { Empty.notifyAll() })
      Empty.synchronized { waiting.start(); Empty.wait(5000) }
      waiting.join()
    }
    println(total)

    println("before")
    println(Loud.value + " " + Greeter.greet + " " + Loud.value)
    println(try Failing.value catch { case e: Throwable => "failed" })
    println(Counter.next() > 1)
  }
}
