/** Members of a value whose type is a type member of a call with an open type argument, not those of a view. */
import scala.language.implicitConversions
trait Gen[A] { type R; def to(a: A): R }
type Aux[A, B] = Gen[A] { type R = B }
def gen[A, B](f: A => B): Aux[A, B] = new Gen[A] { type R = B; def to(a: A) = f(a) }
def const[A, B](b: B): Aux[A, B] = gen(_ => b)
def run[A](g: Gen[A], a: A): g.R = g.to(a)
class Bs { def up: String = "base" }
class St extends Bs { def size: String = "member"; def +(o: Int): String = "plus"; def apply(i: Int): String = "apply"; var fld: Int = 1
  def ==(o: St): String = "eqmember"; def foreach[U](f: Int => U): Unit = f(1); def map[B](f: Int => B): List[B] = List(f(1))
  def update(i: Int, j: Int): Unit = println("update"); def unary_! : String = "not"; type T = Int; val t: T = 4; def ov(i: Int) = "int"; def ov(s: String) = "str" }
class Vw { def size = "view"; def +(o: Int) = "viewplus"; def apply(i: Int) = "viewapply"; def up = "viewup"; def ov(i: Int) = "viewov"; def ov(s: String) = "viewov"
  def map[B](f: Int => B): List[B] = Nil; def foreach[U](f: Int => U): Unit = println("viewforeach"); def update(i: Int, j: Int): Unit = println("viewupdate"); def t = "viewt"; def unary_! = "viewnot"; def ext = "viewext" }
implicit def vw(s: Bs): Vw = new Vw
extension (s: St) def exts: String = "ext"
extension (s: Any) def size2: String = "anyext"
extension (s: St) def size2x: String = "stext"
class Inv[A](val head: A) { def get: A = head }
class Cov[+A](val head: A) { def get: A = head }
class Con[-A](f: A => Unit) { def put(a: A): String = { f(a); "put" } }
def mk = run(const(new St), 2)
def two[A, B](a: A, b: B): (A, B) = (a, b)
trait Sh[T] { def n: String }
trait Lo { given lo: [T] => Sh[T] = new Sh[T] { def n = "low" } }
object Sh extends Lo { given Sh[St] = new Sh[St] { def n = "St" }; given Sh[Int] = new Sh[Int] { def n = "Int" }; given l: [A] => (s: Sh[A]) => Sh[List[A]] = new Sh[List[A]] { def n = "L" + s.n } }
def sh[T](t: T)(using s: Sh[T]) = s.n
@main def openselectedmembers(): Unit =
  println(Inv(run(const(new St), 2)).head + 1)
  println(Inv(run(const(new St), 2)).get + 1)
  println(Cov(run(const(new St), 2)).head(3))
  println(Cov(run(const(new St), 2)).get.apply(3))
  println(Cov(run(const(new St), 2)).head.up)
  println(Cov(run(const(new St), 2)).head.ov(1))
  println(Cov(run(const(new St), 2)).get.ov("a"))
  println(Cov(run(const(new St), 2)).head.t + 1)
  println(!Cov(run(const(new St), 2)).head)
  println(Cov(run(const(new St), 2)).head.exts)
  println(Cov(run(const(new St), 2)).head.size2)
  println(Cov(run(const(new St), 2)).head.size2x)
  println(Cov(run(const(new St), 2)).head.ext)
  Cov(run(const(new St), 2)).head(1) = 2
  Cov(run(const(new St), 2)).head.fld = 2
  for x <- Cov(run(const(new St), 2)).head do println(x)
  println(for x <- Inv(run(const(new St), 2)).get yield x + 1)
  println(two(run(const(new St), 2), run(const(1), 2))._1.size)
  println(two(run(const(new St), 2), run(const(1), 2))._2 + 1)
  println(two(two(run(const(new St), 2), 1), run(const("s"), 2))._1._1.size)
  println(two(1, run(const("s"), 2))._2.length)
  println(Cov(Cov(run(const(new St), 2))).head.head.size)
  println(Cov(run(const(Cov(run(const(new St), 2))), 1)).head.head.size)
  println(List(run(const(1), 2), run(const(2), 2)).sum)
  println(List(run(const(1), 2)).head + 1.5)
  println(List(run(const(1), 2)).map(_ + 1).head / 2)
  println(List(run(const(3), 2), 4).max)
  println(List(run(const("ab"), 2)).head.length)
  println(List(run(const("ab"), 2)).head.map(_.toUpper))
  println(Option(run(const("ab"), 2)).fold(0)(_.length))
  println(Some(run(const(List(1, 2)), 2)).get.map(_ + 1))
  println(Some(run(const((x: Int) => x + 1), 2)).get(5))
  println(Some(run(const((1, "x")), 2)).get._2.length)
  println(Some(run(const(Array(1, 2)), 2)).get.length)
  println(Some(run(const(Array(1, 2)), 2)).get(1))
  println(Some(run(const('a'), 2)).get.toInt)
  println(Some(run(const('a'), 2)).get + 1)
  println(sh(Cov(run(const(new St), 2)).head))
  println(sh(Inv(run(const(1), 2)).get))
  println(sh(List(run(const(1), 2))))
  println(sh(List(run(const(1), 2)).head))
  println(sh(two(run(const(1), 2), 1)._1))
  println(Cov(run(const(new St), 2)).head match { case s: St => s.size })
  println((if true then Cov(run(const(new St), 2)).head else Cov(run(const(new St), 2)).head).size)
  println({ Cov(run(const(new St), 2)).head }.size)
  println(run(const(run(const(new St), 2)), 3).size)
  println(Cov(run(const(run(const(new St), 2)), 3)).head.size)
  println(run(gen((x: Int) => run(const(new St), x)), 2).size)
  println(s"${List(run(const(1), 2)).head + 1}")
  println(List(run(const(new St), 2)).head.asInstanceOf[St].size)
  println(List(run(const(true), 2)).head && true)
  println(List(run(const(new St), 2)).zip(List(run(const(5), 2))).map((a, b) => a.size + (b + 1)))
  println(List(run(const(new St), 2)).head == new St)
  val Cov2 = Cov(run(const(new St), 2)); import Cov2.head.*; println(size)
