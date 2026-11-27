object quotepathtags {
  def main(args: Array[String]): Unit = {
    println(PathTags.show(42))
    println(PathTags.aliased("a"))
  }
}
