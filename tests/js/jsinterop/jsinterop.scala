import scala.scalajs.js

object JsTypes {
  def main(args: Array[String]): Unit = {
    val a = js.Array(1, 2, 3)
    a.push(4)
    println(a.length)
    println(a(0))
    a(1) = 20
    println(a.join(","))
    println(a.join())

    val d = new js.Date(0)
    println(d.getTime())

    val dict = js.Dictionary[Int]()
    dict("one") = 1
    println(dict("one"))
    println(dict.contains("one"))


    val o: Int | String = "s"
    println(o)

    val m = js.Math.max(3, 4)
    println(m)
    println(js.typeOf(a))
    println(js.isUndefined(a))
  }
}
