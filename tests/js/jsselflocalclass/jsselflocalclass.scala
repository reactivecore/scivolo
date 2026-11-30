import scala.scalajs.js

object Jsselflocalclass {
  def main(args: Array[String]): Unit = {
    class JSCons(val head: Any, val tail: JSCons) extends js.Object {
      def ::(x: Any): JSCons = new JSCons(x, this)
      def self: js.Dynamic = js.constructorOf[JSCons]
    }

    class Plain extends js.Object {
      def ctor: js.Dynamic = js.constructorOf[Plain]
    }
    println(js.constructorOf[Plain] == new Plain().ctor)

    val list = "head" :: 2 :: new JSCons(3, null)
    println(list.head)
    println(list.tail.head)
    println(list.tail.tail.head)
    println(list.tail.tail.tail == null)
    println(js.constructorOf[JSCons] == list.self)
  }
}
