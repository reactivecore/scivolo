object Use {
  def main(args: Array[String]): Unit = {
    println(Macros.direct)
    println(Macros.inlined)
    println(Macros.params)
  }
}
