import scala.scalajs.js
import scala.scalajs.js.annotation._

class Holder extends js.Object

object Holder {
  private var setterVar: String = ""

  @JSExportStatic
  def overloaded: String = "got: " + setterVar

  @JSExportStatic
  def overloaded_=(x: String): Unit = setterVar += x

  @JSExportStatic
  def overloaded_=(x: Int): Unit = setterVar += 2 * x

  private var renamedVar: Int = 5

  @JSExportStatic("renamed")
  def renamedProp: Int = renamedVar

  @JSExportStatic("renamed")
  def renamedProp_=(v: Int): Unit = renamedVar += v

  @JSExportStatic("renamed")
  def renamedOverload_=(x: String): Unit = renamedVar += x.length
}

class Props extends js.Object {
  private var v: String = ""

  @JSName("both")
  def both: String = v
  @JSName("both")
  def both_=(x: String): Unit = v += x
  @JSName("both")
  def bothInt_=(x: Int): Unit = v += x * 3
}

object Jsexportstaticsetters {
  def main(args: Array[String]): Unit = {
    val h = js.constructorOf[Holder]
    h.overloaded = "a"
    h.overloaded = 4
    println(h.overloaded)
    h.renamed = 2
    h.renamed = "abc"
    println(h.renamed)
    val p = (new Props).asInstanceOf[js.Dynamic]
    p.both = "x"
    p.both = 2
    println(p.both)
  }
}
