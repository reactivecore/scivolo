object Use {
  def main(args: Array[String]): Unit = {
    println(Each.each(List(List(1, 2), List(3))) {
      case Seq(a, b) => ()
      case _         => ()
    })
    println(Each.each(Map(1 -> 2))(kv => ()))
    println(Each.each("ab")(c => ()))
  }
}
