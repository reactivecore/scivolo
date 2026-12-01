object FlipVar {
  type Flip[A, B] = B => A

  def mk[A]: Flip[A, Int] = _ => null.asInstanceOf[A]

  def main(args: Array[String]): Unit = {
    val x = mk
    val y: Flip[String, Int] = x
    println(y(1))
  }
}
