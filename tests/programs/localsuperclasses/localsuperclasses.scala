import scala.deriving.Mirror

def hashed(): Int =
  class K
  case class K1() extends K
  K1().hashCode & 0

def params(n: Int): String =
  val s = "s" * n
  class K(val a: Int) { def k = s + a }
  case class K1(b: Int) extends K(b + n)
  val k = K1(2)
  s"${k.k} ${k.a} ${k.copy(b = 5).k} ${K1.unapply(k)}"

def generic[T](t: T): String =
  class K[A](val a: A) { def show = s"$a/$t" }
  case class K1[B](b: B) extends K[B](b)
  K1(t).show + K1("x").show

def sealedMirror(x: Int): String =
  sealed abstract class S { def v = x }
  case class A(i: Int) extends S
  case class B() extends S
  val m = summon[Mirror.SumOf[S]]
  val p = summon[Mirror.ProductOf[A]]
  val a: S = p.fromProduct(Tuple1(7))
  s"${m.ordinal(B())} ${m.ordinal(a)} $a ${a.v} ${B().v}"

class Outer(val o: String):
  def m(y: Int): String =
    class K { def ko = o + y }
    case class K1(z: Int) extends K
    object Mk { def mk = K1(y * 2) }
    class Other { def make = K1(1) }
    val k = Mk.mk
    s"${k.ko} $k ${(new Other).make.ko}"

def plain(): String =
  class A(val i: Int)
  class B { def mk(i: Int) = new A(i) }
  object C { def mk = new A(3) }
  s"${new B().mk(4).i} ${C.mk.i}"

def nested(q: Int): String =
  class K { def kq = q }
  def inner(r: Int): String =
    case class K1(r1: Int) extends K
    val k = K1(r)
    s"${k.kq} $k ${k == K1(r)}"
  inner(9)

@main def localsuperclasses(): Unit =
  println(hashed())
  println(params(2))
  println(generic(1))
  println(sealedMirror(3))
  println(Outer("o").m(4))
  println(plain())
  println(nested(8))
