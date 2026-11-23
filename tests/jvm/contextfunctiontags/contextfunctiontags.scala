import scala.collection.mutable.ArrayBuffer

object contextfunctiontags {
  class Ctx(val name: String)
  type Element = Ctx ?=> String

  def elements(trace: ArrayBuffer[Element]): Array[Element] = trace.toArray

  def main(args: Array[String]): Unit = {
    val trace = ArrayBuffer[Element](summon[Ctx].name, summon[Ctx].name.length.toString)
    val all = elements(trace)
    println(all.getClass.getComponentType.getName)
    given Ctx = Ctx("ctx")
    println(all.toList.map(e => e(using summon[Ctx])))
  }
}
