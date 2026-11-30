class Container(val s: String) {
  object Inner {
    def name: String = s + "!"
  }

  def isInner(x: Any): Boolean = x.isInstanceOf[Inner.type]

  def matchInner(x: Any): Int = x match {
    case _: Inner.type => 1
    case _             => 2
  }
}

object Nestedobjecttests {
  def main(args: Array[String]): Unit = {
    val c1 = new Container("a")
    val c2 = new Container("b")
    val x: Any = c1.Inner
    println(x.isInstanceOf[c1.Inner.type])
    println(x.isInstanceOf[c2.Inner.type])
    println(c1.Inner.name)
    println(c1.isInner(x))
    println(c2.isInner(x))
    println(c1.matchInner(x))
    println(c2.matchInner(x))
  }
}
