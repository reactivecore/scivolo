import scala.scalajs.js
import scala.scalajs.js.annotation.*

object Api {
  @JSExportTopLevel("answer") final val answer = 42
}

class Consts extends js.Object {
  final val name = "c"
  final val size = 3
}

object Consts {
  @JSExportStatic final val version = 7
}

object Main {
  def main(args: Array[String]): Unit = {
    println(Api.answer)
    val c = new Consts
    println(c.name + c.size)
    println(c.asInstanceOf[js.Dynamic].size)
    println(Consts.version)
    println(js.constructorOf[Consts].asInstanceOf[js.Dynamic].version)
  }
}
