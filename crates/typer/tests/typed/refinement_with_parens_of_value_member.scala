class E { def w: Any = 3; def v: Int = 4 }
object RefParens5 {
  type K = E { def w(): Int; def v(): String }
  def f(k: K): Int = {
    val b = k.w()
    val c = k.v
    b + c
  }
  def main(args: Array[String]): Unit = println("ran")
}
