object overloadvalueapplies {
  class Tree(val name: String)
  class Ctx(val name: String)

  private inline def matched: Seq[String] = Seq.empty
  private inline def matched(tree: Tree)(using c: Ctx): Seq[String] = Seq(s"${tree.name} in ${c.name}")

  def run(scrutinee: Tree)(using Ctx): Seq[String] =
    if scrutinee.name.isEmpty then matched else matched(scrutinee)

  def main(args: Array[String]): Unit = {
    given Ctx = Ctx("ctx")
    println(run(Tree("t")))
    println(run(Tree("")))
  }
}
