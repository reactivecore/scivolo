import lib.*

object dependenthkaliases {
  def main(args: Array[String]): Unit = {
    println(Api.a10(O1)(List(10)))
    println(Api.boxed(O1)(List(new Box(7))))
    println(Api.byName(O1)(List(3, 4)))
    println(Api.nested(O1)(List(List(4))))
    println(Api.two(O2)(Map("a" -> 6)))
    println(Api.contra(Oc)(_.length))
    println(Api.deep(O1)(List(List(List(List(List(List(List(List(List(List(9))))))))))))
  }
}
