class Outer(val n: Int) {
  class Inner {
    def get: Int = n + 1
  }
  def make: Inner = new Inner
}

object Outerfield {
  def main(args: Array[String]): Unit = println(new Outer(41).make.get)
}
