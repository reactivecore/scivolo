import scala.scalajs.js

object Jsasync {
  def twice(p: js.Promise[Int]): js.Promise[Int] = js.async {
    val x = js.await(p)
    x * 2
  }

  def main(args: Array[String]): Unit = {
    val base = 10
    val p: js.Promise[Int] = js.async {
      val x = js.await(js.Promise.resolve[Int](base))
      val y = js.await(twice(js.Promise.resolve[Int](x + 1)))
      x + y
    }
    p.`then`[Unit]((v: Int) => println(v))
    js.async(println("started"))
    js.async {
      val z = js.await(p)
      println(s"unit block got $z")
    }
  }
}
