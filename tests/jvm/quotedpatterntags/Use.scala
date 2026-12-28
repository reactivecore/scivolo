import patterntags.Macros

object Use {
  def main(args: Array[String]): Unit = {
    println(Macros.besideAnother(1))
    println(Macros.twoTags[Int, String](1))
    println(Macros.innerTag[Int, List[Int]](1))
    println(Macros.innerTag[Int, List[String]](1))
    println(Macros.besideClause[Int, List[Int]](1))
    println(Macros.besideClause[Int, Option[Int]](1))
  }
}
