import scala.scalajs.js

trait Named extends js.Object {
  val name: String
}

object Jsthisfunctions {
  def main(args: Array[String]): Unit = {
    val greet: js.ThisFunction1[js.Dynamic, String, String] =
      (self: js.Dynamic, greeting: String) => greeting + ", " + self.name
    val obj = js.Dynamic.literal(name = "Ada", greet = greet)
    println(obj.greet("Hello"))

    val prefix = "id:"
    val id: js.ThisFunction0[js.Dynamic, String] = (self: js.Dynamic) => prefix + self.name
    println(js.Dynamic.literal(name = "Bob", id = id).id())

    val scala2: Function2[js.Dynamic, Int, Int] = (self, n) => self.base.asInstanceOf[Int] + n
    val converted: js.ThisFunction1[js.Dynamic, Int, Int] = scala2
    println(js.Dynamic.literal(base = 40, add = converted).add(2))

    val call: js.ThisFunction1[Named, Int, String] = (self: Named, n: Int) => self.name * n
    println(call.call(js.Dynamic.literal(name = "ab"), 3))
  }
}
