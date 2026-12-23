object inlinequotetags {
  def main(args: Array[String]): Unit = {
    println(Macros.list[String])
    println(Macros.map[Int])
    println(Macros.empty[Boolean])
    println(Macros.consts)
    println(Macros.explicit[String])
    println(Macros.pattern[Char])
    println(Macros.nested[Long])
    println(Macros.healed[String])
    println(Macros.viaGiven[Char])
    println(Macros.local[String])
  }
}
