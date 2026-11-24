import scala.scalajs.js

object UndefOr {
  def main(args: Array[String]): Unit = {
    val u: js.UndefOr[Int] = 5
    println(u.isDefined)
    val v: js.UndefOr[Int] = js.undefined
    println(v.getOrElse(7))
    println(v.isEmpty)
    println(u.map(_ + 1).get)
    val w: Int | String = 3
    println(w)
    val s: js.UndefOr[String] = js.undefined
    println(s.fold("none")(_.toUpperCase))
    println(js.isUndefined(s))
  }
}
