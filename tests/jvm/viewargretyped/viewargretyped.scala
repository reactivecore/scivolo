import scala.language.implicitConversions

class A:
  def p[T <: AnyVal](x: T, y: Int): String = "A.p"

class B:
  def p(x: String, y: String): String = s"B.p $x $y"

object A:
  implicit def toB(a: A): B = B()

class N:
  def p(x: Long, y: Int): String = "N.p"

class M:
  def p(x: Int, y: String): String = s"M.p $x $y"

object N:
  implicit def toM(n: N): M = M()

val c = true

@main def viewargretyped(): Unit =
  println(A().p(if c then "x" else "y", "s"))
  println(N().p(1, "s"))
  println(N().p(if c then 1 else 2, "s"))
  println(N().p({ val v = 5; v }, "s"))
