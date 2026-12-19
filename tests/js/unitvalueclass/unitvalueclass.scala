/** Value classes over `Unit`, whose locals, parameters and fields hold the boxed unit. */
class Done(val unit: Unit) extends AnyVal { def same(other: Done): Boolean = unit == other.unit }
class Holder(val done: Done)

object unitvalueclass {
  def passed(d: Done): Done = { val copy = d; copy }
  def main(args: Array[String]): Unit = {
    val any: Any = new Done(())
    println(any == any)
    println(any == new Done(println("evaluated")))
    var d = new Done(())
    d = passed(d)
    println(new Holder(d).done.same(d))
    println(any match { case d: Done => d.unit; case _ => "other" })
  }
}
