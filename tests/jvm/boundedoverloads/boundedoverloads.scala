class Gen[E]:
  def put[T <: E](t: T): String = "Gen.put"

class StrGen extends Gen[CharSequence]:
  def put[T <: String](t: T): String = "StrGen.put"

abstract class A[X]:
  def f[T <: X](t: T): String = "A.f"

class B extends A[String]:
  override def f[T <: String](t: T): String = "B.f " + t.length

object boundedoverloads:
  def main(args: Array[String]): Unit =
    val g: Gen[CharSequence] = StrGen()
    println(g.put("s"))
    println(StrGen().put("s"))
    val a: A[String] = B()
    println(a.f("xy"))
