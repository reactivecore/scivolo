import scala.language.implicitConversions

class A(val n: Int):
  def one(x: String): String = "member " + x
  def many(xs: String*): String = "members " + xs
class C(a: A) { def conv(xs: Int*): String = s"view ${a.n} $xs" }
extension (a: A)
  def one(xs: Int*): String = s"extension ${a.n} $xs"
  def many(xs: Int*): String = s"extension many $xs"
class D { def conv(x: String): String = "member " + x }
class E { def conv(xs: Int*): String = s"view $xs" }
given Conversion[D, E] = _ => new E
@main def sequenceargviews(): Unit =
  val is = Seq(1, 2)
  val ss = List("x", "y")
  val a = A(5)
  println(a.one(is*))
  println(a.many(ss*))
  println(a.many(is*))
  println(new D().conv(is*))
