object privdefaultcompanion {
  private final class Impl(val a: Int, val b: String = "b") {
    def this() = this(1)
  }

  def main(args: Array[String]): Unit = println(new Impl().b)
}
