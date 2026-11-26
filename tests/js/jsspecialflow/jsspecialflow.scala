import scala.scalajs.js

object Jsspecialflow {
  def keys(o: js.Object): String = {
    var out = ""
    js.special.forin(o) { k => out += k.toString }
    out
  }

  def main(args: Array[String]): Unit = {
    println(keys(js.Dynamic.literal(a = 1, b = 2, c = 3)))
    js.special.forin(js.Array("x", "y")) { k => println("index " + k) }

    val caught = js.special.tryCatch[Int] { () =>
      js.special.`throw`("boom")
    } { (e: Any) =>
      e.toString.length
    }
    println(caught)

    val fine = js.special.tryCatch[String](() => "fine")((e: Any) => "caught")
    println(fine)

    js.special.tryCatch[Unit] { () =>
      throw new IllegalStateException("scala")
    } { (e: Any) =>
      println(js.special.unwrapFromThrowable(js.special.wrapAsThrowable(e)) == e)
    }
  }
}
