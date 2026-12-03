package bynamesuperargs

abstract class Counted(label: => String, start: Int):
  def show: String = label + ":" + start

object Named extends Counted(start = { println("start"); 1 }, label = "named")

object Pair:
  def unapply(n: Int): Extractor = Extractor(n)

final class Extractor(val n: Int):
  def isEmpty: false = false
  def get: Extractor = this
  def _1: Int = n / 10
  def _2: Int = n % 10

def digits(n: Int): Int = n match
  case Pair(a, b) => a + b
