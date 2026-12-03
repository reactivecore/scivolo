package pkg {
  trait B extends A
  class C extends B
}

object Test {
  def main(args: Array[String]): Unit = {
    val c = new pkg.C
    c.foo()
    val b: pkg.B = c
    b.foo()
  }
}
