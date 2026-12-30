final case class Lng(v: Long) extends AnyVal
object Opaques:
  opaque type Id = Long
  opaque type Wrapped = Lng
  opaque type Other = Int
  def id(v: Long): Id = v
  def wrapped(v: Long): Wrapped = Lng(v)
  def other(v: Int): Other = v
import Opaques.*
final case class ThreeWay(a: Id, b: Other, c: Wrapped, d: Lng, e: String)
final case class Plain(a: Long, b: Lng)
final case class Mixed(a: Id, b: Lng)
final case class Mixed2(a: Long, b: Wrapped)
final case class Ints(a: Id, b: Other)

object Main:
  def m(n: Int): Any = n match
    case 0 => id(1)
    case _ => wrapped(2)
  def i(b: Boolean): Any = if b then id(1) else wrapped(2)
  def w(b: Boolean): Any =
    val x = if b then id(1) else wrapped(2)
    x
  def u(b: Boolean): Any =
    val x: Id | Wrapped = if b then id(1) else wrapped(2)
    x
  def main(args: Array[String]): Unit =
    println(List(m(0), m(1), i(true), i(false), w(true), w(false), u(true), u(false)))
    val t = ThreeWay(id(1), other(2), wrapped(3), Lng(4), "5")
    println(t.productIterator.toList)
    println(Plain(1, Lng(2)).productIterator.toList)
    println(Mixed(id(1), Lng(2)).productIterator.toList)
    println(Mixed2(1, wrapped(2)).productIterator.toList)
    println(Ints(id(1), other(2)).productIterator.map(_.getClass).toList)
    println((id(1), wrapped(2)).toList)
    println(Array[Id | Wrapped](id(1), wrapped(2)).toList)
    println(Array(wrapped(1), wrapped(2)).toList)
