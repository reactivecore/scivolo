// refused: a @JSName of a private js.Symbol of a JS object
import scala.scalajs.js
import scala.scalajs.js.annotation._

class Holder extends js.Object {
  @JSName(Holder.priv)
  def f(): Int = 1
}

object Holder extends js.Object {
  private val priv: js.Symbol = js.Symbol("priv")
  def privSym: js.Symbol = priv
}

object Jsnameprivatemember {
  def main(args: Array[String]): Unit = println(new Holder().f())
}
