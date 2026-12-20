// The standard library's collections: small methods, closures, boxed elements and virtual calls.
// With the name of a part as its argument only that part runs, in five times as many rounds.
import scala.collection.mutable

final case class Item(id: Int, group: Int, weight: Double)

object collections {
  def items(n: Int): Vector[Item] = Vector.tabulate(n)(i => Item(i, (i * 7919) % 101, (i % 13) * 0.5))

  def pipeline(xs: Vector[Item]): Double =
    xs.filter(_.id % 3 != 0).map(x => x.weight + x.group).foldLeft(0.0)(_ + _)

  def groups(xs: Vector[Item]): Long = {
    val sums = mutable.HashMap.empty[Int, Long]
    xs.foreach(x => sums(x.group) = sums.getOrElse(x.group, 0L) + x.id)
    sums.valuesIterator.foldLeft(0L)((a, b) => a ^ b)
  }

  def lists(n: Int): Int = {
    val xs = List.range(0, n)
    xs.zip(xs.map(_ * 3)).collect { case (a, b) if (a ^ b) % 2 == 0 => b - a }.sum
  }

  def ranges(n: Int): Long = {
    var s = 0L
    for (i <- 0 until n; j <- 0 until 10 if (i + j) % 3 == 0) s += i.toLong * j
    s
  }

  def sorting(xs: Vector[Item], round: Int): Int =
    xs.map(x => (x.id * 7919 + round) % 10007).sorted.apply(100)

  def main(args: Array[String]): Unit = {
    val part = args.headOption.getOrElse("")
    val xs = items(20000)
    var (d, l) = (0.0, 0L)
    for (round <- 0 until (if (part.isEmpty) 200 else 1000)) {
      if (part.isEmpty || part == "pipeline") d += pipeline(xs)
      if (part.isEmpty || part == "groups") l += groups(xs)
      if (part.isEmpty || part == "lists") l += lists(20000)
      if (part.isEmpty || part == "ranges") l += ranges(20000)
      if (part.isEmpty || part == "sorting") l += sorting(xs, round)
    }
    println(s"$d $l")
  }
}
