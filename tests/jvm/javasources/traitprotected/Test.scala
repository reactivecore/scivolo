package p2:
  trait B extends p1.A:
    def bar: Int = foo

  class C extends B:
    override def foo: Int = 2

object Test:
  def main(args: Array[String]): Unit =
    println(new p2.C().bar)
