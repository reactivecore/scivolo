import java.time.chrono.{HijrahDate, JapaneseDate}
import java.util.concurrent.locks.AbstractQueuedSynchronizer

class Sync extends AbstractQueuedSynchronizer:
  def condition(): this.ConditionObject = new ConditionObject()

object jdkinherited:
  def main(args: Array[String]): Unit =
    val sb = new java.lang.StringBuilder("hello")
    val dst = new Array[Char](5)
    sb.getChars(0, 5, dst, 0)
    println(dst.mkString("-"))
    val buffer = new java.lang.StringBuffer("world")
    buffer.getChars(0, 5, dst, 0)
    println(dst.mkString("-"))
    sb.setLength(4)
    println(sb.codePointCount(0, sb.length))

    println(JapaneseDate.of(2020, 1, 2).toString())
    println(HijrahDate.of(1441, 5, 7).toString)

    val sync = Sync()
    println(sync.owns(sync.condition()))

    println(java.util.EnumSet.of(java.util.concurrent.TimeUnit.DAYS).clone())

    val cmp = new java.util.Comparator[Int] { def compare(a: Int, b: Int): Int = b - a }
    println(cmp.equals(cmp))
    val byLength: java.util.Comparator[String] = (a, b) => a.length - b.length
    println(byLength.compare("a", "abc"))

    val queue: java.util.Queue[String] = new java.util.LinkedList[String]()
    println(queue.hashCode())
    println(queue.equals(queue))
