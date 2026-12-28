import java.util.function.{Function as JF, Supplier}

type PF[A] = PartialFunction[A, Int]
trait Sam { def go(s: String): Int }

class C {
  def lone(f: PartialFunction[String, Int]): String = "member " + f("a")
  def aliased(f: PF[String]): String = "member " + f("a")
  def generic[A](a: A, f: PartialFunction[A, Int]): String = "member " + f(a)
  def paired(f: PartialFunction[(Int, Int), Int]): String = "member " + f((1, 2))
  def named(n: Int, f: PartialFunction[String, Int]): String = "member " + f("a" * n)
  def sam(f: Sam): String = "member " + f.go("a")
  def two(f: PartialFunction[String, Int]): String = "member " + f("a")
  def two(n: Int): String = "member " + n
  def wide(f: PartialFunction[String, Int]): String = "member " + f("a")
  def repeated(fs: PartialFunction[String, Int]*): String = "member " + fs.map(_("a"))
}

implicit class D(c: C) {
  def lone(f: String => Int): String = "conversion " + f("a")
  def aliased(f: String => Int): String = "conversion " + f("a")
  def generic[A](a: A, f: A => Int): String = "conversion " + f(a)
  def paired(f: (Int, Int) => Int): String = "conversion " + f(1, 2)
  def named(n: Int, f: String => Int): String = "conversion " + f("a" * n)
  def sam(f: String => Int): String = "conversion " + f("a")
  def two(f: String => Int): String = "conversion " + f("a")
  def wide(f: (String, String) => Int): String = "conversion " + f("a", "b")
  def repeated(f: String => Int): String = "conversion " + f("a")
}

def shapes(): Unit = {
  val c = C()
  println("lone " + c.lone(e => e.length))
  println("lone_ " + c.lone(_.length))
  println("aliased " + c.aliased(e => e.length))
  println("generic " + c.generic("a", e => e.length))
  println("paired " + c.paired((a, b) => a + b))
  println("named " + c.named(f = e => e.length, n = 2))
  println("sam " + c.sam(e => e.length))
  println("two " + c.two(e => e.length))
  println("wide " + c.wide((a, b) => a.length + b.length))
  println("repeated " + c.repeated(e => e.length, _.length + 1))
}

trait Own { def go(s: String): Int }
trait Other { def run(s: String): Int }
trait OfPair { def go(p: (Int, Int)): Int }

class S {
  def a(f: String => Int): String = "function " + f("a")
  def a(f: Own): String = "own " + f.go("a")
  def b(f: String => Int): String = "function " + f("a")
  def b(f: JF[String, Int]): String = "java " + f.apply("a")
  def c(f: PartialFunction[String, Int]): String = "partial " + f("a")
  def c(f: Own): String = "own " + f.go("a")
  def pair(f: OfPair): String = "member " + f.go((1, 2))
  def java(f: JF[String, Int]): String = "member " + f.apply("a")
  def mixed(f: PartialFunction[String, Int], g: Own): String = "member " + f("a") + g.go("b")
  def value(f: PartialFunction[String, Int]): String = "member " + f("a")
  def over(f: PartialFunction[String, Int], n: Int): String = "member " + f("a")
  def over(f: PartialFunction[String, Int], s: String): String = "member s " + f("a")
  def pairs(f: PartialFunction[(Int, Int), Int]): String = "member " + f((1, 2))
  def pairs(n: Int): String = "member n"
  def by(f: => PartialFunction[String, Int]): String = "member " + f("a")
  def curried(n: Int)(f: PartialFunction[String, Int]): String = "member " + f("a")
}

implicit class V(s: S) {
  def a(f: Any => Nothing, n: Int): String = "conversion"
  def c(f: String => Int): String = "conversion " + f("a")
  def pair(f: (Int, Int) => Int): String = "conversion " + f(1, 2)
  def java(f: String => Int): String = "conversion " + f("a")
  def mixed(f: String => Int, g: String => Int): String = "conversion " + f("a") + g("b")
  def value(f: String => Int): String = "conversion " + f("a")
  def over(f: String => Int, n: Int): String = "conversion " + f("a")
  def pairs(f: (Int, Int) => Int): String = "conversion " + f(1, 2)
  def by(f: String => Int): String = "conversion " + f("a")
  def curried(n: Int)(f: String => Int): String = "conversion " + f("a")
}

def size(s: String): Int = s.length

@main def partialmembers(): Unit = {
  shapes()
  val s = S()
  println("c " + s.c(x => x.length))
  println("a " + s.a(x => x.length) + ", " + s.a(_.length) + ", " + s.a(size) + ", " + s.a { case x => x.length })
  println("b " + s.b(x => x.length) + ", " + s.b(_.length) + ", " + s.b(size) + ", " + s.b { case x => x.length })
  println("java " + s.java(x => x.length) + ", " + s.java(_.length) + ", " + s.java(size) + ", " + s.java { case x => x.length })
  println("pair " + s.pair((x, y) => x + y))
  println("pair_ " + s.pair(_ + _))
  println("mixed " + s.mixed(x => x.length, y => y.length))
  println("value " + s.value(_.length) + ", " + s.value { case x => x.length })
  println("over " + s.over(x => x.length, 1) + ", " + s.over(x => x.length, "s"))
  println("pairs " + s.pairs((x, y) => x + y))
  println("by " + s.by(x => x.length))
  println("curried " + s.curried(1)(x => x.length))
}
