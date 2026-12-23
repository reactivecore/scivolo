import lib.*

object refinementaliases {
  def main(args: Array[String]): Unit = {
    println(Api.self(O3)(Map(1 -> "x")))
    println(Api.size(O4)(Map(1 -> "a", 2 -> 3)))
    val b = new IntBox(List(3, 4))
    val o: Option[Int] = Api.first(b)
    val l: List[Int] = Api.one(b)(7)
    println(o)
    println(l)
  }
}
