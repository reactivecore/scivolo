package sdbdiagnostics

class Diagnostics:
  private[this] val hidden = 1

  def pure(x: Int): Int =
    x
    x + hidden

  def unchecked(x: Any): Boolean = x match
    case _: List[String] => true
    case _ => false

  def unreachable(x: Any): Int = x match
    case _: String => 1
    case _: String => 2
    case _ => 3

  def refutable(o: Option[Int]): Int =
    val Some(y) = o
    y

  def float: Float = 16777217

  final val big = 9007199254740993L
  def double: Double = big
