import java.io.{FilterReader, StringReader}
import java.util as ju
import java.util.{BitSet, Comparator, PriorityQueue}

trait Closer:
  def close(): Unit

object jdkjavalibgaps:
  case class A(n: Int)
  case class Rect(x: Int, y: Int)

  def main(args: Array[String]): Unit =
    val r = new FilterReader(new StringReader("asdf")) {}
    println(r.read().toChar)

    val c = new FilterReader(new StringReader("qwer")) with Closer {}
    println(c.read().toChar)
    c.close()

    val defaults = new ju.Properties:
      override def propertyNames(): ju.Enumeration[?] = ju.Collections.emptyEnumeration[String]()
    println(defaults.propertyNames().hasMoreElements)

    println(BitSet.valueOf(Array[Byte](5)))

    val cmp = Comparator.comparingInt((_: A).n)
    println(cmp.compare(A(1), A(2)))

    val pq = new PriorityQueue[Rect](11, Comparator.comparingInt((r: Rect) => r.x * r.y))
    pq.add(Rect(2, 3))
    pq.add(Rect(1, 2))
    println(pq.poll())
