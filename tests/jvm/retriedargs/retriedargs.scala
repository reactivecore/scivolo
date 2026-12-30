import scala.language.implicitConversions

// The arguments of calls that do not fit, typed again for the call on the converted qualifier.

object Later {
  class A { def m(p: Int, r: Int) = "A" }
  extension (a: A) def m(p: Int => Int, r: Int) = "B" + p(1) + r
  def run() = {
    println(A().m(_ + 1, { val y = 1; y }))
    println(A().m(_ + 1, List(1).map(x => x + 1).sum))
    println("abc".contains(_ > 'a', { val y = 1; y }))
  }
  extension (s: String) def contains(p: Char => Boolean, n: Int): Boolean = s.count(p) >= n
}

object Tupled {
  class A { def m(p: (Int, Int)) = "A"; def one(p: Int) = "A" }
  extension (a: A) { def m(p: String, r: Int) = "B" + p + r; def one(p: Int, r: Int) = "B" + p + r }
  def run() = {
    println(A().m("a", { val y = 1; def h = y + 1; h }))
    println(A().one(1, { class K(val z: Int); K(4).z }))
  }
}

object Named {
  class A { def m(kp: Option[Int], ks: Int => Int) = "A"; def n(p: Long) = "A"; def t(p: Int) = "A" }
  implicit class B(a: A) {
    def m(p: Option[Int], s: Int => Int) = "B" + p + s(3)
    def n(p: Long, q: String) = "B" + p + q
    def t(p: Int, q: Int = 5) = "B" + p + q
  }
  def run() = {
    println(A().m(p = None, s = x => { val z = x; def h = z + 1; h }))
    println(A().n(p = 5, q = { val s = "q"; s }))
    println(A().t(q = 2, p = 1))
  }
}

object TooFew {
  def len(s: String) = s.length
  def ov(x: Int) = x + 100
  def ov(x: String) = x.length
  class A {
    def m(p: String => Int, r: Any, z: Int) = "A"
    def f(p: Int => Int, z: Int) = "A"
    def o(p: Int => Int, s: Int) = "A"
  }
  object Exts { extension (a: A) {
    def m(p: String => Int, r: => Any) = "B" + p("abc") + r
    def f(p: Int => Int) = "B" + p(3)
    def o(p: Int => Int, s: String) = "B" + p(1) + s
  } }
  given Exts.type = Exts
  def run() = {
    println(A().m(len _, new Object { override def toString = "an" }))
    println(A().f(x => { val z = x; z + 1 }))
    println(A().o(ov, "s"))
  }
}

object UsingClause {
  trait S[T] { def n: String }
  given S[Int] = new { def n = "I" }
  given S[String] = new { def n = "S" }
  def us(using s: S[Int]): String = s.n
  def mk[T](using s: S[T]): List[T] = { println(s.n); Nil }
  class A { def m(x: List[String], y: Int) = "A"; def u(x: String, y: Int) = "A" }
  class B { def m(x: List[String], y: String) = "B" + x + y; def u(x: String, y: String) = "B" + x + y }
  implicit def ab(a: A): B = B()
  def run() = { println(A().m(mk, "s")); println(A().u(us, "s")) }
}

object Assigned {
  class A { def m(p: Int) = "A" }
  class B { def m(p: String) = "B" + p }
  implicit def ab(a: A): B = B()
  def run() = {
    println(A().m({ var v = "q"; v += 1; v }))
    println(A().m({ val ar = Array("a", "b"); ar(0) += 5; ar.mkString }))
  }
}

@main def Test = {
  Later.run()
  Tupled.run()
  Named.run()
  TooFew.run()
  UsingClause.run()
  Assigned.run()
}
