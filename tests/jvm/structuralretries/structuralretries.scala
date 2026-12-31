import scala.language.implicitConversions
import scala.reflect.Selectable.reflectiveSelectable

class Wide:
  def m(x: String, y: Int = 7): String = "wide " + x + y
  def two(a: Int, b: Int): Int = a * b

type Narrow = { def m(x: Int): String; def two(a: Int): Int; def cur(a: Int)(b: Int): Int }

given Conversion[Narrow, Wide] = _ => { println("converted"); Wide() }

type Extended = { def e(x: Int): String }
extension (r: Extended)
  def e(x: String): String = "extension " + x
  def e(x: String, y: String): String = "extension " + x + y

class Rec(m: Map[String, Any]) extends Selectable:
  def selectDynamic(n: String): Any = m(n)
  def applyDynamic(n: String)(as: Any*): Any = n + as.mkString("(", ",", ")")

type Point = Rec { def f(x: Int): String; val n: Int }
class Named { def f(x: String): String = "named " + x }
given Conversion[Point, Named] = _ => Named()

@main def structuralretries(): Unit =
  val r: Narrow = new { def m(x: Int) = "narrow " + x; def two(a: Int) = a; def cur(a: Int)(b: Int) = a - b }
  println(r.m(1))
  println(r.m("s"))
  println(r.m(y = 3, x = "q"))
  println(r.two(3) + r.two(3, 4) + r.cur(5)(3))
  println(List("x", "y").map(r.m(_)))
  println(r.m("a" + r.m(2)))
  val e: Extended = new { def e(x: Int) = "own " + x }
  println(e.e("s") + e.e(4) + e.e("s", "t"))
  val p = Rec(Map("n" -> 1)).asInstanceOf[Point]
  println(p.f(1) + p.f("s") + p.n)
