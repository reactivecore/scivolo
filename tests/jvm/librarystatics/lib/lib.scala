package lib
import scala.annotation.static
class Task(val n: Int)
object Task:
  @static val base: Int = 40
  @static var count: Int = 0
  @static def add(i: Int): Int = base + i
  @static def same[A](a: A): A = a
  def plain(i: Int): Int = i
