trait Fact { protected def factory: String = "f" }
trait Ctx
trait Snip { outer: Ctx & Fact =>
  inline def direct(n: Int): String = outer.factory + n
  implicit inline def view(inline n: Int): Option[String] = Some(outer.factory + n)
}
trait Both extends Snip with Ctx with Fact
object selfprotectedinline extends Both {
  def main(args: Array[String]): Unit = {
    println(direct(1))
    val o: Option[String] = 3
    println(o)
    println(new Other().a)
  }
}
class Other extends Both { def a = direct(2) }
