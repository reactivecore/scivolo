import scala.scalajs.js
import scala.scalajs.js.annotation._

class Holder extends js.Object {
  @JSName(Syms.pub)
  def g(): Int = 2
}

object Syms extends js.Object {
  val pub: js.Symbol = js.Symbol("pub")
}

@js.native
@JSGlobal("Symbol")
object NativeSym extends js.Object {
  val iterator: js.Symbol = js.native
}

class It extends js.Object {
  @JSName(NativeSym.iterator)
  def it(): js.Iterator[Int] = js.Array(7, 8).jsIterator()
}

object Jsnamejsobject {
  def main(args: Array[String]): Unit = {
    val h = new Holder
    println(h.g())
    println(h.asInstanceOf[js.Dynamic].selectDynamic("g") == js.undefined)
    println(js.typeOf(Syms.asInstanceOf[js.Dynamic].pub))
    println(js.Dynamic.global.Array.from(new It).asInstanceOf[js.Array[Int]].toList)
  }
}
