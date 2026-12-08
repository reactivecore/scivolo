package sdb3.defs

trait T[A]:
  def m(a: A): A
  val tv: Int

class C[X](val p: Int, var q: String, r: Long) extends T[X]:
  self =>
  def this(p: Int) = this(p, "", 0L)
  def m(a: X): X = a
  val tv = 1
  private[defs] var v = 2
  lazy val lz = 3
  type Alias = Int
  type Abstract <: AnyRef
  def `odd name`(x: Int)(using y: String): Int = x
  def poly[U, V >: U](u: U, xs: U*): V = u
  object Inner

object C:
  def apply(): C[Int] = new C(1)

case class K(a: Int, b: String = "")

enum Color(val rgb: Int):
  case Red extends Color(1)
  case Green extends Color(2)
  case Mix(c: Int) extends Color(c)

given intOrd: Ordering[Int] = Ordering.Int
given Ordering[String] = Ordering.String

extension (s: String) def twice: String = s + s

def top(x: Int): Int =
  val local = x + 1
  var count = 0
  def inner(y: Int): Int = y + local
  val (a, b) = (1, 2)
  val f = (z: Int) => z + a
  for i <- List(1, 2) do count += i
  x match
    case n: Int if n > 0 => inner(n) + b
    case _ => f(count)

implicit class RichInt(val i: Int):
  def twiceI: Int = i * 2

class Later(a: Int, b: Int = 2)

def sum(xs: List[Int]): Int =
  val total = xs.foldLeft(0)(_ + _)
  total

object Main:
  @main def run(): Unit = println(top(1))
