// Calls that fail after constraints changed before their arguments, retried with a view on the
// qualifier: the arguments stay typed against the failed member's parameter types.
import scala.language.implicitConversions

case class KW[T](x: T)

class KA:
  def f(x: Long, y: Int): Long = 0L
  def p[T](x: T, y: Int): String = "KA.p"
  def g[T](x: Long, t: T, y: Int): T = t
  def w(x: KW[Long], y: Int): Long = 0L
  def h(x: Long, y: Long, z: Long): Long = 0L
  def b(x: => Long, y: Int): Long = 0L
  def n(x: => Long, y: Int): Long = 0L

class KB:
  def f(x: Any, y: String): Any = x
  def p(x: Any, y: String): String = s"KB.p ${x.getClass.getName} $x $y"
  def g(x: Any, t: Any, y: String): String = x.getClass.getName
  def w(x: Any, y: String): String = x.asInstanceOf[KW[?]].x.getClass.getName
  def h(x: Any, y: Any, z: Any): String = s"${kshow(x)} ${kshow(y)} ${kshow(z)}"
  def b(x: => Any, y: String): Any = x
  def n(x: Any, y: String): String = kshow(x)

object KA:
  implicit def toKB(a: KA): KB = KB()

def kid[T](t: T): T = t
def kshow(x: Any): String = x.getClass.getName
def kside(i: Int): Unit = println(s"side $i")

@main def keptliteralviews(): Unit =
  val a = KA().f(5, "s")
  val b = kid(KA().f(5, "s"))
  val c = kshow(KA().f(5, "s"))
  val d = kshow(kid(KA().f(5, "s")))
  println(s"${kshow(a)} ${kshow(b)} $c $d")
  println(KA().p({ kside(6); 3 }, "s"))
  println(kid(KA().p({ kside(7); 4L }, "t")))
  println(kshow(kid(KA().f({ val v = 5; v }, "s"))))
  println(kid(KA().p(List(1), "u")))
  println(kshow(kid(KA().f(kid(5), "s"))))
  println(kid(KA().w(KW(5), "s")))
  println(KA().g(5, 1, "s"))
  println(kid(KA().g(5, 1, "s")))
  println(kshow(kid(KA().f(KA().f(5, "s").toString.length, "t"))))
  println(kid(KA().p({ val l = List(5); l.head }, "v")))
  println(kshow(KA().f(KA().f(5, "s"), "t")))
  println(kshow(KA().f(List(KA().f(5, "s")).head, "t")))
  println(KA().f(KA().f(5, "s").getClass.getName.length, "t"))
  println(KA().f(KA().f(5, "s").getClass.getName, "t"))
  println(KA().h(KA().f(5, "s"), 7, 8))
  println(KA().h(1, KA().f(5, "s"), 8))
  println(kshow(KA().b(5, "t")))
  println(KA().n({ kside(8); 5 }, "u"))
