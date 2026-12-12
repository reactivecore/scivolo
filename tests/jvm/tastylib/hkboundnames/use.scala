object Use {
  def main(args: Array[String]): Unit = {
    println(KeyMap.toJson(Map(1 -> "one")))
    println(W.keyMapW[Int, String, Map].w(Map(2 -> "two")))
    val p: Map[Int, String] = Opaques.pairs(Map(3 -> "three"))
    println(KeyMap.toJson(p))
    val s = new Shadow[Int] {}
    val l: s.F[String] = s.wrap(4)
    println(l)
  }
}
