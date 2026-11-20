class Box(val size: Int) {
  def twice: Int = size * 2
}

object Prefixident {
  val box = new Box(21)

  def main(args: Array[String]): Unit = {
    import box.*
    println(size)
    println(twice)
  }
}
