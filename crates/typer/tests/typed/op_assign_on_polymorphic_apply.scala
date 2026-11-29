class Foo
class Table {
  def update[B](x: B, b: Int): Unit = {}
  def apply[B](x: B) = 1
}

object Test {
  def run(): Unit = {
    val t = new Table
    val f = new Foo
    t(f) += 1
  }
}
