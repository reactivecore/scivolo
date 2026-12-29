// Conversion values and extension containers that fail, so that another candidate applies: an ambiguous
// implicit argument, or a transparent inline given that expands to an error.
import scala.compiletime.{erasedValue, error}
import scala.language.implicitConversions

class C
given c1: C = C()
given c2: C = C()
class R(s: String) { def foo: String = s }

class A
trait LowA { implicit def low(a: A): R = R("low") }
object A extends LowA { given high: (c: C) => Conversion[A, R] = _ => R("high") }

class B
trait LowB { implicit def low(b: B): R = R("low") }
object B extends LowB { implicit def high(implicit c: C): Conversion[B, R] = _ => R("high") }

class T(val s: String)
object T {
  transparent inline given failing: [A] => Conversion[A, T] = error("no")
  given long: Conversion[Long, T] = x => T("long" + x)
}

class M(val s: String)
trait LowM { given low: [A] => Conversion[A, M] = _ => M("low") }
object M extends LowM {
  transparent inline given high: [A] => Conversion[A, M] = inline erasedValue[A] match {
    case _: Int => ((a: A) => new M("high")): Conversion[A, M]
    case _ => error("no")
  }
}

class E
class First { extension (e: E) def go(using C): String = "first" }
class Second { extension (e: E) def go: String = "second" }
trait LowE { given first: First = First() }
object E extends LowE { given second: (d: DummyImplicit) => Second = Second() }

object misfitviews {
  def main(args: Array[String]): Unit = {
    val a: R = A()
    println(a.foo + " " + A().foo)
    val b: R = B()
    println(b.foo + " " + B().foo)
    val t: T = 1L
    println(t.s)
    val i: M = 1
    val s: M = "s"
    println(i.s + " " + s.s)
    println(E().go)
  }
}
