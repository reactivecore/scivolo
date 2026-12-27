class Show[From, To](val f: From => To)
given Show[String, Int] = new Show(_.length)
given Show[String, Long] = new Show(_.length.toLong)
trait P[T] { def id: String }
given P[Int] with { def id = "int" }
given P[String] with { def id = "string" }

object dsl {
  extension [From](source: From) {
    def into[To](using s: Show[From, To]): Option[To] = Some(s.f(source))
    def into[To](twice: Boolean)(using s: Show[From, To]): List[To] = List(s.f(source), s.f(source))
    def conv[A](x: Int): String = "conv int " + x
    def conv[A](x: String): String = "conv string " + x
    def two[A, B](using P[A], P[B]): String = "two " + summon[P[A]].id + summon[P[B]].id
    def two[A](using P[A]): String = "one " + summon[P[A]].id
    def plain[A]: String = "plain"
    def plain[A](x: Int): String = "plain " + x
    def bnd[A <: String](x: Any): String = "bnd string"
    def bnd[A <: Int](x: Int): String = "bnd int"
    def cur[A](x: Int)(y: Int): String = "cur int"
    def cur[A](x: Int)(y: String): String = "cur string"
    def dep[A](a: A): String = "dep a"
    def dep[A](a: A, b: A*): String = "dep a b"
  }
}
trait Key { type T }
class IntKey extends Key { type T = Int }
object fun {
  def d(k: Key)(x: k.T): String = "d key"
  def d(k: Key)(x: String): String = "d string"
  def e(k: Key)[B](x: k.T): String = "e key"
  def e(k: Key)[B](x: String): String = "e string"
  def g[A](a: A)[B](x: Int): String = "g int"
  def g[A](a: A)[B](x: String): String = "g string"
  def k(a: Int)[B](x: Int): String = "k int"
  def k(a: Int)[B](x: String): String = "k string"
  def m[A](a: A)[B](using P[B]): String = "m using"
  def m[A](a: A)[B](x: Int): String = "m int"
  def r(x: Int)[A]: First = new First
  def r(x: Int)[A](using P[A]): Second = new Second
  def u(x: Int)[A](using P[A]): First = new First
  def u(x: Int)[A](using Show[A, Int]): Second = new Second
}
class First { def first = "first" }
class Second { def member = "member of Second" }
extension (f: First) def member: String = "extension of First"
extension [F](s: F) {
  def sel[A]: First = new First
  def sel[A](using P[A]): Second = new Second
}

import dsl.*

object extoverloads {
  def main(args: Array[String]): Unit = {
    println("abc".into[Int](true))
    println("abc".into[Int].get)
    println("abc".into[Int])
    val o: Option[Long] = "abc".into[Long]
    println(o)
    println("abc".into[Long](twice = true).size)
    println(1.conv[Int](1))
    println(1.conv[Int]("a"))
    println(1.plain[Int])
    println(1.plain[Int](4))
    println(1.plain[Int].length)
    println(1.bnd[Int](1))
    println(1.cur[Int](1)("s"))
    println(1.cur[Int](1)(2))
    println(1.dep[Int](1))
    println(1.dep[Int](1, 2))
    println(fun.g(1)[Int]("s"))
    println(fun.g(1)[Int](2))
    println(fun.k(1)[Int]("s"))
    println(fun.k(1)[Int](2))
    println(fun.m(1)[Int](2))
    println(fun.m(1)[Int])
    println(fun.m(1)[Int].length)
    val key = new IntKey
    println(fun.d(key)("a") + fun.d(key)(3) + fun.e(key)[Int]("a") + fun.e(key)[Int](3))
    println(into("abc")[Int](true))
    val f: Boolean => List[Int] = "abc".into[Int]
    println(f(true))
    println(fun.r(1)[Int].member + ", " + 1.sel[Int].member)
    println(fun.u(1)[String].member + ", " + fun.u(1)[String].first)
  }
}
