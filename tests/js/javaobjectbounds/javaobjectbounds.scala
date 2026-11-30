import java.util as ju

object JavaObjectBounds {
  case class A(n: Int)

  def main(args: Array[String]): Unit = {
    val nulls = ju.Comparator.nullsFirst(null)
    println(nulls.compare("a", "b"))
    println(nulls.compare(null, "b"))
    val byN = ju.Comparator.comparingInt((_: A).n)
    println(byN.compare(A(1), A(2)))
    val empty = ju.Collections.emptyList()
    println(empty.size())
    val list = new ju.ArrayList()
    list.add("x")
    println(list.get(0))
    val none = ju.Optional.empty()
    println(none.isPresent())
  }
}
