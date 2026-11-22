import supers.*

class Both extends Base with Twice

class Stacked extends BasicStack with Doubling

trait Shifting extends Stack {
  abstract override def push(x: Int): List[Int] = super.push(x + 10)
}

class ShiftedLast extends BasicStack with Doubling with Shifting

class DoubledLast extends BasicStack with Shifting with Doubling

object Supers {
  def main(args: Array[String]): Unit = {
    val b = new Both
    println(b.f)
    println(b.g(1))
    println(new Stacked().push(3))
    println((new BasicStack with Doubling).push(4))
    println(new ShiftedLast().push(1))
    println(new DoubledLast().push(1))
  }
}
