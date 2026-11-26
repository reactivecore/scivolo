// Calls that fail after constraints changed before their arguments, retried with a view on the
// qualifier: the arguments stay typed against the failed member's parameter types.
import scala.language.implicitConversions

class KA:
  def f(x: Long, y: Int): Long = 0L
  def p[T](x: T, y: Int): String = "KA.p"

class KB:
  def f(x: Any, y: String): Any = x
  def p(x: Any, y: String): String = s"KB.p ${x.getClass.getName} $x $y"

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
