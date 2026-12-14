case class Book(author: String, title: String)

object namedsplices:
  def main(args: Array[String]): Unit = println(lib.Macros.schema[Book])
