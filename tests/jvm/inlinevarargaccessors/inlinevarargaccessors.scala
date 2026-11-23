object inlinevarargaccessors {
  class TypeError(msg: String) extends Exception(msg) {
    override def getMessage: String = s"TE: ${super.getMessage}"
  }
  class Tree
  type TreeWithErrors = (Tree, List[String])

  private inline def withNoErrors(inline tree: => Tree): TreeWithErrors =
    try (tree, List.empty)
    catch case tp: TypeError => withErrors(tp.getMessage, "second")

  private def withErrors(errors: String*): TreeWithErrors = (new Tree, errors.toList)

  def synthesize(fail: Boolean): TreeWithErrors =
    withNoErrors(if fail then throw new TypeError("m") else new Tree)

  def main(args: Array[String]): Unit = {
    println(synthesize(true)._2)
    println(synthesize(false)._2)
  }
}
