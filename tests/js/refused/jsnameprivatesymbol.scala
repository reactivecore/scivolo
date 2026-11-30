// refused: a @JSName of a js.Symbol local to an object's constructor
import scala.scalajs.js
import scala.scalajs.js.annotation._

class Holder extends js.Object {
  @JSName(Holder.priv)
  def f(): Int = 1
}

object Holder extends js.Object {
  private val priv: js.Symbol = js.Symbol("priv")
}

object Jsnameprivatesymbol {
  def main(args: Array[String]): Unit = println(new Holder().f())
}
