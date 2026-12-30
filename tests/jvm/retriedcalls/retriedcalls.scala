import scala.language.implicitConversions

// Calls that do not fit and are typed again on their qualifier or value converted, or as a call of an extension.

object NamedArguments {
  class A { def r(x: Int, y: Int) = "A"; def f(x: Int, y: Int = 1) = "A" }
  class B { def r(x: String, y: String) = "B " + x + y; def f(x: String, z: String = "dz", y: String = "dy") = s"B $x $z $y" }
  given Conversion[A, B] = _ => B()
  def e(s: String) = { println(s); s }
  def run() = {
    println(A().r(x = "a", y = "b"))
    println(A().f(y = e("1"), x = e("2")))
    println(A().f("k"))
  }
}

object ResultWithApply {
  class A { def apply(i: Int) = "A" }
  class B { def apply(s: String) = "B " + s }
  class Src
  implicit def a(x: Src): A = A()
  implicit def b(x: A): B = B()
  def src(): Src = Src()
  val s = Src()
  def run() = { println(src()("a")); println(s("b")) }
}

object UsingClauseFirst {
  class A { def par(i: Int) = "A" }
  class B { def par(using n: DummyImplicit)(s: String) = "B " + s }
  implicit def ab(a: A): B = B()
  class X { def e(implicit d: DummyImplicit) = "X" }
  class Y { def e(y: Int) = "Y " + y }
  implicit def xy(x: X): Y = Y()
  def run() = { println(A().par("a")); println(X().e(y = 1)) }
}

object ValuesConverted {
  class Foo { def apply(s: String) = "Foo " + s }
  class Bar { def apply(i: Int) = "Bar " + i; def apply(f: (Int, Int) => Int) = "Bar f" + f(1, 2) }
  implicit def fb(f: Foo): Bar = Bar()
  class X {
    def u(using DummyImplicit): Foo = Foo()
    def pp[A]: Foo = Foo()
    def foo: Foo = Foo()
    def foo(b: Boolean) = "X"
    val v: Foo = Foo()
  }
  val x = X()
  def run() = {
    println(x.u(1)); println(x.u("a")); println(x.pp(2)); println(x.foo(3)); println(x.v((a, b) => a - b))
  }
}

object OwnQualifierConverted {
  class Miss
  class Foo { def apply(s: String) = "Foo"; def apply(l: List[Int]) = "Foo" }
  class Need { def apply(using Miss)(s: String) = "Need" }
  class X { def o: Foo = Foo(); def m: Need = Need() }
  class Y { def o(b: Boolean) = "Y.o"; def m(b: Boolean) = "Y.m" }
  implicit def xy(x: X): Y = Y()
  def run() = { println(X().o(true)); println(X().m(true)) }
}

object Functions {
  class E { def at(n: Int, f: String => Int): String = "member " + f("a") }
  implicit class F(e: E) { def at(n: String, f: String => Int): String = "conversion " + f(n) }
  class C { def m(f: ((Int, String)) => Int): String = "member"; def p(f: Int => Int): String = "member" }
  class V {
    def m(f: (String, String) => Int): String = "conversion " + f("a", "b")
    def p(f: (Int, String) => Int): String = "conversion " + f(1, "xx")
  }
  given Conversion[C, V] = _ => V()
  class S { def r(b: Boolean): String = "member" }
  class T { def r(f: Int => Any): String = "conversion " + f(1) }
  given Conversion[S, T] = _ => T()
  def count[A](a: A*): Int = a.length
  def plus(a: Int, b: String): Int = a + b.length
  def run() = {
    println(S().r(count(_))); println(S().r(x => List(x, x)))
    println(E().at("abc", s => s.length)); println(C().m((a, b) => a.length)); println(C().p(plus _))
  }
}

object Extensions {
  class A { def foo(i: Int) = "A"; def me(using ops: Ops) = foo("a") }
  class Ops { extension (a: A) def foo(s: String): String = "ops" }
  class C { def m(f: String => Int): Any = "member" }
  extension (c: C) def m(f: (Int, String) => Int): Any = "extension " + f(1, "xx")
  def ov(a: Int, b: String): Int = a + b.length
  def ov(a: Int): Int = a
  def run() = { println(A().me(using Ops())); println(C().m(ov)) }
}

object QualifierInstantiated {
  class K[A](x: A) { def m(f: A => Int): Any = f(x) }
  def ov(a: Int, b: String): Int = 1
  def ov(x: (Int, String)): Int = 2
  def run() = println(K((a = 1, b = "xx")).m(ov))
}

object Tupled {
  class W { def has[A >: Char](a: A): Any = a }
  class C { def has(s: CharSequence): Any = "member" }
  object C { implicit def w(c: C): W = W() }
  class A { def f(p: (Int, Int)): Any = "A" + p }
  class B { def f(x: String, y: String): Any = "B" + x + y }
  given Conversion[A, B] = _ => B()
  def run() = { println(C().has("", 3)); println(A().f(1, 2)); println(A().f("a", "b")) }
}

object Effects {
  class A(val s: String) { def f(i: Int): A = A("A") }
  class B(s: String) { def f(a: A): A = A(s + "(" + a.s + ")"); def f(t: String, u: String): A = A(s + t + u) }
  given Conversion[A, B] = a => { println("conv " + a.s); B(a.s) }
  def a = { println("qualifier"); A("a") }
  def e(s: String) = { println("argument " + s); s }
  def run() = {
    println(a.f(e("x"), e("y")).s)
    val b = A("b")
    println(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b.f(b)))))))))))).s)
  }
}

@main def Test = {
  NamedArguments.run()
  ResultWithApply.run()
  UsingClauseFirst.run()
  ValuesConverted.run()
  OwnQualifierConverted.run()
  Functions.run()
  Extensions.run()
  QualifierInstantiated.run()
  Tupled.run()
  Effects.run()
}
