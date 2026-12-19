/** Lazy values in arguments of superclass constructors of named classes; dotty's class fails with a VerifyError. */
object lazysuperargclass {
  class Base(val n: Int)
  class C(a: Int) extends Base({ lazy val x = a + 1; x + x })
  class D[T](t: T, k: Int) extends Base({ lazy val x = t.toString; x.length + k })

  def main(args: Array[String]): Unit = {
    class L(a: Int) extends Base({ lazy val x = a * 3; x })
    println(new C(1).n); println(new D("ab", 1).n); println(new L(2).n)
  }
}
