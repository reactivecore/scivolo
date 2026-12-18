/** An exhausted heap throws OutOfMemoryError, which the program catches and goes on after. */
object outofmemory {
  def main(args: Array[String]): Unit = {
    var keep: List[Array[Long]] = Nil
    try {
      while (true) keep = new Array[Long](131072) :: keep
    } catch {
      case e: OutOfMemoryError => println("caught")
    }
    keep = Nil
    var small: List[String] = Nil
    try {
      while (true) small = ("x" * 8) :: small
    } catch {
      case e: OutOfMemoryError => println("caught small")
    }
    small = Nil
    System.gc()
    println(new Array[Long](1024).length)
  }
}
