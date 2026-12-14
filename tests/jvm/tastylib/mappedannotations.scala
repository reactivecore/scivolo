package scala.probe

// Annotation arguments that refer to what a type map replaces: parameters, `this`, type parameters.

class ann(n: Any) extends scala.annotation.StaticAnnotation
class of[T] extends scala.annotation.StaticAnnotation
class two(a: Any, b: Any) extends scala.annotation.StaticAnnotation

trait Base[A] {
  def size: Int = 1
  def get(a: A): A @of[A] = a
  def len: Int @ann(size) = size
  def both(k: Int)(a: A): A @two(k + size, a) = a
  def one(k: Int): Int @ann(k) = k
  def gen[T](t: T, a: A): List[T @two(t, a)] = List(t)
  def par(k: Int)(j: Int @ann(k)): Int = j + k
}

class Sub extends Base[String] {
  val g = get("x")
  val l = len
  val b = both(1)("y")
}

trait Over extends Base[String] {
  override def one(k: Int): Int @ann(k) = super.one(k + 1)
  override def gen[T](t: T, a: String): List[T @two(t, a)] = super.gen(t, a)
  override def par(k: Int)(j: Int @ann(k)): Int = super.par(k)(j)
}

class Explicit(val i: Int) {
  def p: Int @ann(Explicit.this.i) = i
  def self: Any @two(1, Explicit.this) = this
  class Deep { def z: Int @ann(i) = i }
}

object Mapped {
  def id(x: Int): Int @ann(x) = x
  val three = id(3)
  def generic[F[_], X](f: F[X]): F[X] @of[F[X]] = f
  val gl = generic(List(1))
  val fn = (y: Int) => id(y)
  def curried(a: Int): (b: Int) => Int @two(a, b) = b => a + b
  val cu = curried(1)
  val res: Int = cu(2)
  inline def inl(inline m: Int): Int @ann(m) = m
  val il = inl(4)
  def opt(i: Int): Option[Int @ann(i)] = Some(i)
  val op = opt(6).map(_ + 1)
  def mixed(k: Int, xs: Int*): Int @two(k, xs) = k + xs.length
  val mi = mixed(three, 1, 2)
  def named(i: Int, j: Int): Int @two(i, j) = i - j
  val na = named(j = { print("j "); 1 }, i = { print("i "); 2 })
  def byName(x: => Int): Int @ann(x) = x
  val bn = byName(5)
  def twice(a: Int)(b: Int @ann(a)): Int @two(a, b) = a * b
  val tw = twice(3)(4)
  def tup(x: Int, y: String): (Int @ann(x), String @two(y, x)) = (x, y)
  val tu = tup(1, "z")
  extension (x: Int) def ext(y: Int): Int @two(x, y) = x + y
  val ex = 1.ext(2)
  val explicit = new Explicit(8)
  val ep = explicit.p
  val es = explicit.self
  val deep = new explicit.Deep
  val dz = deep.z
  val fresh = new Explicit(9).p
}

object Inlines {
  inline def one[T](n: Int, x: T) = { val a: List[T @ann(n)] = List(x); a }
  val r = one(3, "x")
  def k: Int = 4
  val s = one(k, "y")
  inline def local(n: Int) = { val z = n + 1; val a: Int @ann(z) = z; a }
  val t = local(5)
}

object Runs extends Over {
  def main(args: Array[String]): Unit = {
    import Mapped.*
    println((three, gl, fn(1), res, il, op, mi, na, bn, tw, tu, ex, ep, es == explicit, dz, fresh))
    val sub = new Sub
    println((sub.g, sub.l, sub.b, one(1), gen(2, "a"), par(1)(2)))
  }
}
