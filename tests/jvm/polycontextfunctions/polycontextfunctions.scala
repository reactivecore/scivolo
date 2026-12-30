trait Show[A] { def s(a: A): String }
given Show[Int] = i => "i" + i
given Show[String] = i => "s" + i
trait N[T] { def n: String }
object N { given a: N[[A] => Int ?=> A] = new N[[A] => Int ?=> A] { def n = "ctx" } }
trait Ord[A] { type T; def t: T }
object OI extends Ord[Int] { type T = String; def t = "t" }
trait T { def f: [A] => (List[A]) ?=> Int; val g: [A] => (x: A) ?=> x.type }
class I extends T { def f = [A] => (l: List[A]) ?=> l.size; val g: [A] => (x: A) ?=> x.type = [A] => (x: A) ?=> x }
case class Box(f: [A] => A ?=> (A, A))
enum E { case C(f: [A] => A ?=> String) }

/** Polymorphic function types and functions with context parameters. */
object polycontextfunctions {
  type Sh = [A] => A => Show[A] ?=> String
  type Sh2 = [A] => (Show[A], Show[Int]) ?=> A => String
  type D = [A] => (x: Ord[A]) ?=> x.T
  type P = [A: Ordering] => List[A] ?=> A
  type K = [F[_], A <: AnyRef, B >: Null] => (F[A], Option[B]) ?=> (F[A], B)
  def all(f: Sh, g: Sh2): String = f(1) + f("x") + g[Int](1) + g[String]("y")
  def self: Sh2 = [A] => (s: Show[A], i: Show[Int]) ?=> (a: A) => s.s(a) + i.s(3)
  def len[A](using l: List[A]): Int = l.size
  def run(f: [A] => (List[A]) ?=> Int): Int = f(using List("a", "b")) + f[Int](using List(1))
  def plain(f: [A] => A => Int): Int = f(1)
  def ov(f: [A] => A ?=> String): String = "ctx"
  def ov(f: Int): String = "int"
  inline def twice(inline f: [A] => A ?=> List[A]): List[Any] = f[Int](using 1) ++ f[String](using "b")
  inline def id(f: [A] => A ?=> List[A]): List[Int] = f(using 1)
  extension (f: [A] => A ?=> List[A]) def go: List[Int] = f(using 9)

  def calls(): Unit = {
    println(summon[N[[A] => Int ?=> A]].n)
    println(all([A] => (a: A) => (s: Show[A]) ?=> s.s(a), self))
    println(all([A] => (a: A) => summon[Show[A]].s(a), [A] => (s, i) ?=> a => s.s(a) + i.s(4)))
    println(List[Sh2](self, self).map(f => f[Int].apply(2)).mkString)
    val o: Option[[A] => Show[A] ?=> A => String] = Some([A] => (s: Show[A]) ?=> (a: A) => s.s(a))
    println(o.get.apply[Int].apply(7))
    println(run([A] => (l: List[A]) ?=> l.size))
    println(run([A] => l ?=> l.size))
    println(run([A] => (l: List[A]) ?=> len))
    val f: [A] => A ?=> Int = [A] => (a: A) ?=> 1
    println(plain(f))
    println(ov([A] => (a: A) ?=> "z"))
  }

  def forms(): Unit = {
    val d: D = [A] => (x: Ord[A]) ?=> x.t
    val s: String = d[Int](using OI)
    println(s)
    val p: P = [A: Ordering] => (l: List[A]) ?=> l.min
    println(p[Int](using summon[Ordering[Int]], List(3, 1)))
    given List[Int] = List(5, 4)
    println(p[Int])
    val k: K = [F[_], A <: AnyRef, B >: Null] => (fa: F[A], b: Option[B]) ?=> (fa, b.getOrElse(null))
    println(k[List, String, String](using List("a"), None))
    println(k(using Option("a"), Some("z")))
    val prim: [A] => (Int, Long, Double, A) ?=> Double = [A] => (i: Int, l: Long, d: Double, a: A) ?=> i + l + d
    println(prim[String](using 1, 2L, 3.5, ""))
    val u: [A] => A ?=> Unit = [A] => (a: A) ?=> println(a)
    u(using "unit")
    val any: Any = prim
    println(any.isInstanceOf[Function4[?, ?, ?, ?, ?]])
    lazy val l: [A] => A ?=> A = { println("init"); [A] => (a: A) ?=> a }
    println(l(using 6L))
    println(l(using 'c'))
  }

  def main(args: Array[String]): Unit = {
    calls()
    forms()
    val t: T = new I
    println(t.f[Int](using List(1)))
    println(t.g[String](using "a").length)
    Box([A] => (a: A) ?=> (a, a)) match { case Box(f) => println(f[Int](using 4)) }
    E.C([A] => (a: A) ?=> a.toString) match { case E.C(f) => println(f(using 5)) }
    println(twice([A] => (a: A) ?=> List(a)))
    println(id([A] => (a: A) ?=> List(a, a)))
    val f: [A] => A ?=> List[A] = [A] => (a: A) ?=> List(a)
    println(f.go)
    given c: ([A] => A ?=> List[A]) = f
    println(summon[[A] => A ?=> List[A]][Int](using 3))
  }
}
