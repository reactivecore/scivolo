/** Default arguments of context function types. */
object contextdefaults {
  type C[X] = X ?=> String
  def one[T](t: T)(f: Int ?=> String = t.toString * summon[Int]): String = f(using 2)
  def two(x: Int, s: String)(f: (Int, String) ?=> String = summon[String] + summon[Int]): String = f(using x, s)
  def three(f: C[Int] = "v" + summon[Int]): String = f(using 7)
  def four(x: Int)(f: Int ?=> String ?=> String = summon[String] + summon[Int] + x): String = f(using 3)(using "q")
  def five(f: Int ?=> Int ?=> Int = (i: Int) ?=> (j: Int) ?=> i - j): Int = f(using 9)(using 2)
  def six(f: Int ?=> Int = { val y = summon[Int]; y * 2 }): Int = f(using 21)
  class K(val f: Int ?=> Int = summon[Int] + 1)(g: String ?=> String = summon[String] * 2) { def r = f(using 1) + g(using "z") }
  class Foo[A](run: A ?=> Int) { def foo[T](a: A)(f: A ?=> Int = run): Int = f(using a); def bar(a: A): Int = foo[String](a)() }
  class CC(val f: Int ?=> Int = summon[Int] - 1)
  def run2(using Int): Int = summon[Int] * 10
  def seven(f: Int ?=> Int = run2): Int = f(using 6)
  inline def eight(f: Int ?=> Int = summon[Int]): Int = f(using 8)
  trait T1 { def m(f: Int ?=> Int = summon[Int]): Int }
  object T2 extends T1 { def m(f: Int ?=> Int): Int = f(using 11) }
  def main(a: Array[String]): Unit = {
    println(one(5)()); println(two(1, "s")()); println(three()); println(four(8)()); println(five()); println(six())
    println(new K()().r); println(new Foo[Int](summon[Int] + 100).bar(5)); println(new CC().f(using 5)); println(seven())
    println(eight()); println(T2.m())
  }
}
