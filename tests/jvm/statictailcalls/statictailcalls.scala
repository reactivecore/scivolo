import scala.annotation.static
import scala.annotation.tailrec

class Sums(val n: Int)
object Sums:
  @static @tailrec def loop(i: Int, acc: Long): Long = if i == 0 then acc else loop(i - 1, acc + i)
  @static @tailrec def named(i: Int, acc: Long): Long = if i == 0 then acc else Sums.named(i - 1, acc + i)
  @static def plain(i: Int, fs: List[() => Int]): List[Int] =
    if i == 0 then fs.take(3).map(_()) else plain(i - 1, (() => i) :: fs)
  @static def generic[A](xs: List[A], last: Option[A]): Option[A] =
    if xs.isEmpty then last else generic(xs.tail, Some(xs.head))
  @static def even(i: Int): Boolean = i == 0 || { i != 1 && even(i - 2) }
  @static def swap(a: Int, b: Int, n: Int): String = if n == 0 then s"$a $b" else swap(b, a, n - 1)

@main def Test(): Unit =
  println(Sums.loop(1000000, 0))
  println(Sums.named(1000000, 0))
  println(Sums.plain(100000, Nil))
  println(Sums.generic(List.range(0, 100000), None))
  println(Sums.even(1000001))
  println(Sums.swap(1, 2, 100001))
