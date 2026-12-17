import scala.scalanative.runtime.struct

/** `@struct` values passed, returned, merged at an `if`, carried through a loop and read. */
@struct class Pair(val a: Int, val b: Long)

@struct class Mixed(val flag: Boolean, val small: Byte, val ratio: Double) {
  def scaled(by: Int): Double = if (flag) ratio * by else small.toDouble
}

object structvalues {
  def make(a: Int): Pair = new Pair(a, a * 2L)

  def swap(p: Pair): Pair = new Pair(p.b.toInt, p.a.toLong)

  def pick(first: Boolean, x: Pair, y: Pair): Pair = if (first) x else y

  @scala.annotation.tailrec
  def sum(acc: Pair, i: Int, n: Int): Pair =
    if (i == n) acc else sum(new Pair(acc.a + i, acc.b + make(i).b), i + 1, n)

  def main(args: Array[String]): Unit = {
    val p = make(3)
    println(p.a + p.b)
    val acc = sum(new Pair(0, 0L), 0, 5)
    println(s"${acc.a} ${acc.b}")
    val q = swap(pick(args.isEmpty, acc, p))
    println(s"${q.a} ${q.b}")
    val m = new Mixed(q.a > 10, -7, 1.5)
    println(s"${m.flag} ${m.small} ${m.scaled(4)} ${new Mixed(false, 9, 0.0).scaled(4)}")
  }
}
