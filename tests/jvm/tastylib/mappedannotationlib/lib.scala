class ann(n: Int) extends scala.annotation.StaticAnnotation
class fun(f: Int => Int) extends scala.annotation.StaticAnnotation
class tg[T]extends scala.annotation.StaticAnnotation
class mix[T](n: Int, t: T) extends scala.annotation.StaticAnnotation

object A { def g(k: Int): Int @ann(k) = k; val a = g(3) }

object M {
  def h[T](x: T): T @tg[T] = x
  val b = h("b")
  def two[T](n: Int, t: T): List[T @mix[T](n + 1, t)] = List(t)
  val c = two(4, "c")
  def n: Int = 5
  val d = two(n, 'd')
  def poly[U](u: U) = two(1, u)
  def clos(k: Int): Int @fun((x: Int) => x + k) = k
  val closed = clos(2)
}

class C[T](val v: T, val i: Int) {
  def m: T @tg[T] = v
  def p: Int @ann(i) = i
  val q = p
}

object N {
  val c = new C("s", 1)
  val m = c.m
  val p = c.p
  def outer[A](a: A, i: Int) = {
    def inner(j: Int): A @mix[A](i + j, a) = a
    inner(i)
  }
}

// Annotations that refer to a local value or a parameter outside its method: dotty crashes when
// it pickles `sum`, and when it compiles use.scala against its own TASTy of the others.
object Escaping {
  val block = { val z = 1; A.g(z) }
  def local = { val z = 2; def in(q: Int): Int @ann(q + z) = q; in(5) }
  def add(a: Int, b: Int @ann(a)): Int = a + b
  val sum = add
  def applied[X](op: Int => X): X = op(7)
  def boxed(k: Int): C[List[Int @ann(k)]] = new C(List(k), k)
  val box = applied(boxed)
  val exact: C[List[Int]] = box
}
