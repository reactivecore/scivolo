object inlinequotetags {
  def main(args: Array[String]): Unit = {
    println(Macros.list[String])
    println(Macros.map[Int])
    println(Macros.empty[Boolean])
    println(Macros.consts)
    println(Macros.healed[String])
    println(Macros.viaGiven[Char])
  }
}
