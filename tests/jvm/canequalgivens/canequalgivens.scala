object canequalgivens {
  extension [T, R](left: T) infix def same(right: R)(implicit eq: CanEqual[T, R]): Boolean = left == right

  def main(args: Array[String]): Unit = {
    println(Option((1, "a")) same Some(1 -> "a"))
    println(Option(1) same None)
    println(List(1) same Nil)
  }
}
