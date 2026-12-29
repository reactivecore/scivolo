import scala.language.implicitConversions

object NamedArgument {
  class A { def go(l: List[Int]): String = "own" }
  class R0 { def go[T](s: T, i: Int = 7): String = "inner" }
  class R1 { def go(s: String): String = "outer"; def go(s: String, i: Int): String = "outer2" }
  implicit def v1(a: A): R1 = R1()
  object In {
    implicit def v0(a: A): R0 = R0()
    def run: String = A().go(s = "a")
  }

  class B { def two(i: Int): String = "own" }
  object Ext { extension (b: B) def two(s: String): String = "ext"; def run: String = B().two(s = "a") }
}

object SingletonParameter {
  class M(val n: String)
  class M2(n: String) extends M(n)
  class C
  given C = C()
  object O {
    implicit def a(x: 3): M = M("def")
    given b: (c: C) => Conversion[3, M2] = _ => M2("given")
    def run: String = { val m: M = 3; m.n }
  }
}

object AmbiguousArgument {
  class X
  class R(val name: String) { def foo: String = name }
  class Two
  object Two { given one: Two = Two(); given two: Two = Two() }
  trait Lo { implicit def c1(x: X)(implicit b: Two): R = R("c1") }
  object R extends Lo { implicit def c0(x: X): R = R("c0") }

  class A
  class Ops(s: String) { extension (a: A) def foo: String = s }
  object A { given ops: (t: Two) => Ops = Ops("ext"); implicit def c(a: A): R = R("conversion") }
  class B
  class BOps(s: String) { extension (b: B) def foo: String = s }
  trait LoB { given ops: (t: Two) => BOps = BOps("lo") }
  object B extends LoB { given hi: BOps = BOps("hi") }

  def run: String = { val r: R = X(); r.name + " " + A().foo + " " + B().foo }
}

object CompanionAndParent {
  class M(val n: String)
  trait LoM { given c1: [A] => Conversion[A, M] = _ => M("c1"); implicit def c2(x: String): M = M("c2") }
  object M extends LoM { implicit def c0[A](x: A): M = M("c0") }
  def m(x: M): String = x.n
  def run: String = m("s")
}

object UsingArgumentPassed {
  class Mo(val n: String)
  given mo: Mo = Mo("mo")
  val mk: Mo = Mo("mk")
  class Ops(val n: String) { def before(using m: Mo)(p: Int): String = n + m.n }
  class St
  object St { extension (s: St) def before(using m: Mo)(p: Int): String = "ext" + m.n }
  implicit def c0(s: St): Ops = Ops("c0")
  implicit def c2(s: St)(using Mo): Ops = Ops("c2")
  def run: String = St().before(using mk)(1)
}

object MethodArgument {
  class D
  given D()
  class M { def run(using D)(f: Int => Int): String = "conversion"; def two(f: Int => Int, i: Int): String = "two" }
  class A { def run(b: Boolean): String = "own"; def two(b: Boolean, i: Int): String = "own" }
  object A { extension (x: A) def run(using D)(f: Int => Int): String = "extension" }
  def ident[T](t: T): T = t
  implicit def c0(using d: D)(x: A): M = M()
  def run: String = A().run(ident) + " " + A().two(ident, 1)
}

object ContainersInPairs {
  trait Ops[T] { def n: String; extension (t: T) def show: String = n }
  def mo[T](s: String): Ops[T] = new Ops[T] { def n = s }
  trait Lo { given low: [T] => Ops[T] = mo("low") }
  object Ops extends Lo { given f: Ops[Long] = mo("long"); given a: Ops[Int] = mo("int") }
  def run: String = { import Ops.given; 1.show }
}

object viewrank {
  def main(args: Array[String]): Unit = {
    println(NamedArgument.In.run + " " + NamedArgument.Ext.run)
    println(SingletonParameter.O.run)
    println(AmbiguousArgument.run)
    println(CompanionAndParent.run)
    println(UsingArgumentPassed.run)
    println(MethodArgument.run)
    println(ContainersInPairs.run)
  }
}
