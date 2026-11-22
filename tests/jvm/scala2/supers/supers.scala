import supers.*

class Both extends Base with Twice

class Stacked extends BasicStack with Doubling

object Supers {
  def main(args: Array[String]): Unit = {
    val b = new Both
    println(b.f)
    println(b.g(1))
    println(new Stacked().push(3))
    println((new BasicStack with Doubling).push(4))
  }
}
