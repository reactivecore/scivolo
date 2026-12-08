package sdb5.infos

sealed abstract class Shape[+A, -B]:
  def area: Double
  val sides: Int
  var label: String
  protected def hidden: Int = 1
  protected[this] def mine: Int = 2
  private[infos] def scoped: Int = 3
  protected[infos] def shared: Int = 4
  private[this] val own = 5
  lazy val cached: Int = own
  implicit val ordering: Ordering[Int] = Ordering.Int
  infix def combine(other: Shape[?, ?]): Int = sides + other.sides

final case class Square(side: Double, var name: String) extends Shape[Int, Int]:
  def area: Double = side * side
  val sides = 4
  var label = "square"
  override protected def hidden: Int = 2
  override def toString: String = name

open class Base(val v: Int):
  type T
  type Alias = List[Int]
  type Refined = Base { type T = Int; def w: Int }

trait Marker
object Marker extends Marker

object Ops:
  opaque type Meter = Double
  transparent inline def two: Int = 2
  given Ordering[Meter] = Ordering.fromLessThan((a, b) => a < b)
  def local(k: Int): Int =
    class Counter(start: Int):
      private var n = start
      def next(): Int = { n += k; n }
    val c = Counter(k)
    c.next() + c.next()
  def matched(x: Any): Int = x match
    case xs: List[t] => xs.size
    case _ => 0

enum Color(val rgb: Int):
  case Red extends Color(1)
  case Green extends Color(2)
