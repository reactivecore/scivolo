import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
trait ExportedBag extends js.Any {
  @JSName("realName") def renamed: String = js.native
  @JSBracketAccess def at(i: Int): String = js.native
}

class ScalaBagHolder(val bag: ExportedBag) {
  export bag.{renamed, at}
}

class JsBagHolder(val bag: ExportedBag) extends js.Object {
  export bag.{renamed, at}
}

object ExportNativeMembers {
  def main(args: Array[String]): Unit = {
    val raw = js.Dynamic.literal(realName = "r")
    raw.updateDynamic("0")("zero")
    val bag = raw.asInstanceOf[ExportedBag]
    println(new ScalaBagHolder(bag).renamed + new ScalaBagHolder(bag).at(0))
    val holder = new JsBagHolder(bag)
    println(holder.renamed + holder.at(0))
    val dyn = holder.asInstanceOf[js.Dynamic]
    println(js.typeOf(dyn.renamed) + " " + js.typeOf(dyn.realName) + " " + js.typeOf(dyn.at))
  }
}
