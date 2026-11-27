package subset

import scala.annotation.targetName

trait Named:
  val prefix: String = "n:"
  lazy val tag: String = prefix + name
  var hits: Int = 0
  def name: String
  def label(): String =
    hits += 1
    s"$tag/$hits"

abstract class Base(val id: Int, more: String*):
  def extra: Int = more.length
  @deprecated("use id", "1.0") def oldId: Int = id

final class Wrapped(val underlying: Int) extends AnyVal:
  def doubled: Wrapped = Wrapped(underlying * 2)
  @targetName("plus") def ++(o: Wrapped): Wrapped = Wrapped(underlying + o.underlying)

case class Point(x: Int, y: Int) derives CanEqual

object Registry:
  class Entry(val key: String):
    def describe(using p: Point): String = s"$key@${p.x}"
  def sum[A: Numeric](xs: A*): A = xs.sum
  def lazily(x: => Int): Int = x + x
