final class Cell(val value: Int, val next: Cell)

object alloc {
  def build(n: Int): Cell = {
    var c: Cell = null
    var i = 0
    while (i < n) { c = new Cell(i, c); i += 1 }
    c
  }

  def sum(c: Cell): Long = {
    var s = 0L
    var p = c
    while (p != null) { s += p.value; p = p.next }
    s
  }

  def main(args: Array[String]): Unit = {
    var total = 0L
    var keep: Cell = null
    var i = 0
    while (i < 400) {
      val c = build(200000)
      if (i % 16 == 0) keep = c
      total += sum(c) + sum(keep) % 7
      i += 1
    }
    println(total)
  }
}
