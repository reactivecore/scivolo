import scala.scalajs.js

object Main {
  def wrap[A](a: A, tag: String): js.Object = {
    class Box[T](val t: T) extends js.Object {
      def show(): String = tag + ":" + t
    }
    val box: js.Object = new Box[A](a)
    box
  }

  def main(args: Array[String]): Unit = {
    class Local[T](val t: T) extends js.Object {
      def x: Int = 1
    }
    println(new Local[Int](1).x)
    println(new Local[String]("s").t)
    println(wrap(3, "n").asInstanceOf[js.Dynamic].show())
    println(wrap("v", "s").asInstanceOf[js.Dynamic].show())
  }
}
