import lib.*

object refinementaliases {
  def main(args: Array[String]): Unit = {
    println(Api.self(O3)(Map(1 -> "x")))
    println(Api.size(O4)(Map(1 -> "a", 2 -> 3)))
  }
}
