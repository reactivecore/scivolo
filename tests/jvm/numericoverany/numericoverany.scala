import scala.language.implicitConversions

// Two conversions of one object take a number, one by widening and one as it is.

class L(val s: String)

object L {
  implicit def fromLong(x: Long): L = L("long")
  implicit def fromAny(x: Any): L = L("any")
}

class D(val s: String)

object D {
  implicit def fromDouble(x: Double): D = D("double")
  implicit def fromAnyVal(x: AnyVal): D = D("anyval")
}

class T(val s: String)

object T {
  implicit def fromChar(x: Char): T = T("char")
  implicit def fromFloat(x: Float): T = T("float")
  implicit def fromAll[X](x: X): T = T("all")
}

class U(val s: String)

object U {
  implicit def fromUnion(x: Long | String): U = U("union")
  implicit def fromBoth(x: Long & Matchable): U = U("both")
  implicit def fromAny(x: Any): U = U("any")
}

class N(val s: String) {
  def *(o: N): String = s + "*" + o.s
  def tell(i: Int): String = s + i
}

object Numbers {
  implicit def fromInt(i: Int): N = N("int")
  implicit def fromLong(i: Long): N = N("long")
  implicit def fromDouble(i: Double): N = N("double")
  implicit def fromAny(x: Any): N = N("any")
}

def l(xs: L*): Unit = println(xs.map(_.s).mkString(" "))
def d(xs: D*): Unit = println(xs.map(_.s).mkString(" "))
def t(xs: T*): Unit = println(xs.map(_.s).mkString(" "))
def u(xs: U*): Unit = println(xs.map(_.s).mkString(" "))

@main def numericoverany(): Unit = {
  val b: Byte = 1
  val i = 1
  val one: L = 1
  println(one.s)
  l(1, 'c', 1.0f, 2L, "s", b, i, (1: Byte))
  d(1, 'c', 1.0f, 2L, 1.0, true, b, i)
  t(1, 'c', 1.0f, 2L, 1.0, "s", b, i)
  u(1, 2L, "s", 'c')

  import Numbers.*
  println(1.tell(2) + " " + 'c'.tell('d') + " " + 1f.tell(3) + " " + i.tell(4) + " " + "s".tell(5) + " " + b.tell(6))
  val n = N("n")
  println(n * 1 + " " + n * 'c' + " " + n * 1L + " " + n * 1f + " " + n * "s" + " " + n * i)
}
