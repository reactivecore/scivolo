type I = Int
type Mega = (I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I) ?=> Int

trait Declared {
  def one: Int ?=> Int
  def two(x: Int): Int ?=> String ?=> Int
  def unit: Int ?=> Unit
  def mega: Mega
}

class Implementing extends Declared {
  def one: Int ?=> Int = summon[Int] + 7
  def two(x: Int): Int ?=> String ?=> Int = x + summon[Int] + summon[String].length
  def unit: Int ?=> Unit = println(summon[Int])
  def mega: Mega = 42
}

trait Stacked {
  def b(x: Int): Int ?=> Int = x + summon[Int]
}

trait More extends Stacked {
  override def b(x: Int): Int ?=> Int = super.b(x) * 10
}

class Calling extends More

object ContextBridges {
  def main(args: Array[String]): Unit = {
    given Int = 3
    given String = "ab"
    val d: Declared = new Implementing
    println(d.one)
    println(d.two(1))
    d.unit
    println(d.mega)
    println(new Calling().b(1))
  }
}
