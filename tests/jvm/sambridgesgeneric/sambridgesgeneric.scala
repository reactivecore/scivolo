//> using scala 3.9.0
// The lambda of a trait re-declaring a function's method with a generic result, called as the
// trait and as the function.

trait ConSR[+R] extends (String => R):
  def apply(t: String): R

object sambridgesgeneric {
  def main(args: Array[String]): Unit = {
    val b: ConSR[Int] = (x: String) => x.length
    println(b("abc"))
    val g: String => Int = b
    println(g("ab"))
  }
}
