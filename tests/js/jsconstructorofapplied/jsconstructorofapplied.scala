import scala.scalajs.js

class MyBox[T](val x: T) extends js.Object

object Jsconstructorofapplied {
  type Arr = js.Array[Int]

  def main(args: Array[String]): Unit = {
    println(js.constructorOf[js.Array[?]] == js.Dynamic.global.Array)
    println(js.constructorOf[js.Array[Int]] == js.Dynamic.global.Array)
    println(js.constructorOf[Arr] == js.Dynamic.global.Array)
    val box = js.constructorOf[MyBox[?]]
    println(js.Dynamic.newInstance(box)(5).x)
    println(js.constructorOf[MyBox[String]] == box)
  }
}
