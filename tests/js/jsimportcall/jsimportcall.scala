import scala.scalajs.js

object Jsimport {
  def main(args: Array[String]): Unit = {
    val p = js.`import`[js.Dynamic]("node:path")
    p.`then`[Unit]((m: js.Dynamic) => println(m.basename("/a/b.txt")))
    println(js.typeOf(js.`import`.meta))
  }
}
