import scala.scalajs.js

object Jsimportcall {
  def main(args: Array[String]): Unit = {
    val path = js.`import`[js.Dynamic]("path")
    val printed: js.Function1[js.Dynamic, Unit] = m => println(m.basename("/a/b.txt"))
    path.`then`[Unit](printed)
    println(js.typeOf(js.`import`.meta))
    val url = js.`import`.meta.asInstanceOf[js.Dynamic].url
    println(js.typeOf(url))
    println(url.asInstanceOf[String].startsWith("file:"))
  }
}
