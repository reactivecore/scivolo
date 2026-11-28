trait Ord[T <: Ord[T]]:
  def self: T
  def name: String

class I3 extends Ord[I3]:
  def self: I3 = this
  def name: String = "I3"

class Box[X](val x: X):
  def name: String = "box"

trait Two[A <: Box[Box[B]], B]:
  def a: A
class T2 extends Two[Box[Box[Int]], Int]:
  def a: Box[Box[Int]] = Box(Box(1))

trait Cov[A <: Box[List[B]], B]:
  def a: A
class C2 extends Cov[Box[List[Int]], Int]:
  def a: Box[List[Int]] = Box(List(1, 2))

trait Contra[A <: Box[B => Int], B]:
  def a: A
class K2 extends Contra[Box[Int => Int], Int]:
  def a: Box[Int => Int] = Box(_ + 1)

trait Low[A >: Box[Box[B]], B]:
  def a: A
class L2 extends Low[Any, Int]:
  def a: Any = "low"

object Ranges:
  def self2(a: Any): String = a match
    case x: Ord[t] => x.self.self.name
    case _ => "none"
  def self3(a: Any): String = a match
    case x: Ord[t] => x.self.self.self.name + x.self.name
    case _ => "none"
  def two(a: Any): String = a match
    case x: Two[a, b] => x.a.name + x.a.x.name
    case _ => "none"
  def cov(a: Any): Int = a match
    case x: Cov[a, b] => x.a.x.size
    case _ => 0
  def contra(a: Any): String = a match
    case x: Contra[a, b] => x.a.name
    case _ => "none"
  def low(a: Any): Any = a match
    case x: Low[a, b] => x.a
    case _ => "none"

@main def FboundedPatternRanges(): Unit =
  println(Ranges.self2(I3()))
  println(Ranges.self3(I3()))
  println(Ranges.two(T2()))
  println(Ranges.cov(C2()))
  println(Ranges.contra(K2()))
  println(Ranges.low(L2()))
