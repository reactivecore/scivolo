//> using scala 3.9.0
// Lambdas of traits overriding a function's method: closures where the erasures agree, else
// anonymous classes with bridges.

trait ConTU[-T] extends (T => Unit):
  def apply(t: T): Unit

trait ConII extends (Int => Int):
  def apply(t: Int): Int

trait Len { def f(x: String): Int }
trait LenOrSame extends Len { def f(x: Int): Int = x }

object sambridges {
  def main(args: Array[String]): Unit = {
    val a: ConTU[Int] = (x: Int) => println(x)
    a(1)
    val c: ConII = (x: Int) => x * 2
    println(c(21))
    val f: Int => Int = c
    println(f(4))
    val l: LenOrSame = (s: String) => s.length
    println(l.f("ab") + l.f(5))
  }
}
