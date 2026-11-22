class Cell(n: Int) {
  lazy val doubled: Int = { println("doubling"); n * 2 }
  lazy val name: String = "cell" + n
}

object Lazylocals {
  lazy val shared: List[Int] = List(1, 2)
  lazy val label: String = "label"
  lazy val unit: Unit = println("unit")

  def local(k: Int): Int = {
    lazy val x: Int = { println("x"); k + 1 }
    lazy val s: String = "s" + k
    if (k > 0) x + x + s.length else 0
  }

  def captured(k: Int): List[Int] = {
    lazy val y: Int = k * 10
    List(1, 2).map(i => i + y)
  }

  def main(args: Array[String]): Unit = {
    val c = new Cell(3)
    println(c.doubled + c.doubled)
    println(c.name)
    println(shared)
    println(label + label)
    unit
    unit
    println(local(2))
    println(captured(1))
  }
}
