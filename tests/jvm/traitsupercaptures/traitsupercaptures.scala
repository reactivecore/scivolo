// `super` calls in local methods of local traits that capture values (#1133). Built by Scala Native, it
// prints 15.
object traitsupercaptures {
  def superCall(a: Int): Int = {
    def f(i: Int): Int = i * 10 + a
    trait P { def m(b: Int): Int = { def g(y: Int): Int = f(y) + b; g(1) } }
    trait Q extends P { override def m(b: Int): Int = { def g(y: Int): Int = super.m(y) + a; g(b) } }
    class K extends Q
    new K().m(1)
  }

  def main(args: Array[String]): Unit = println(superCall(4))
}
