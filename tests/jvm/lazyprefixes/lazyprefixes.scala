class LazyOuter(val x: Int) {
  class Inner(val z: Int) {
    def sum(): Int = x + z
  }
}

object Lazyprefixes {
  def main(args: Array[String]): Unit = {
    lazy val lz = new LazyOuter(7)
    println(new lz.Inner(1).sum())
    class Sub extends lz.Inner(2)
    println(new Sub().sum())
  }
}
