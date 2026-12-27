import _root_.paths.*

object Mixed {
  def main(args: Array[String]): Unit = {
    val pair = new Pair(Cell("l"), Cell(2))
    println(pair.showFirst(pair.second))
    println(Fixed.take(pair.first))
  }
}
