trait T {
  def t: String = "T"
}

class C {
  class I {
    def i: String = "I"
  }
}

class D extends C {
  class J extends I with T
}

object Test {
  val d = new D
  val x: C { type I <: T } = d.asInstanceOf[C { type I <: T }]
  def show(y: x.I): String = y.i

  def main(args: Array[String]): Unit = {
    val j = new d.J
    val y: x.I = j.asInstanceOf[x.I]
    val n: x.I = new x.I
    println(show(y))
    println(y.isInstanceOf[T])
    println(n.i)
  }
}
