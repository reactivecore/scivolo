package supers

trait Base {
  def f: Int = 1
  def g(x: Int): String = "g" + x
}

trait Twice extends Base {
  override def f: Int = super.f * 2
  override def g(x: Int): String = super.g(x + 1) + "!"
}

trait Stack {
  def push(x: Int): List[Int]
}

class BasicStack extends Stack {
  def push(x: Int): List[Int] = List(x)
}

trait Doubling extends Stack {
  abstract override def push(x: Int): List[Int] = super.push(x * 2)
}
