abstract class Th { def apply(): Any }

class In {
  val m = "member"
  def f(): Th = new Th { def apply(): Any = new Th { def apply(): Any = m } }
}

object Anonouters {
  def main(args: Array[String]): Unit = println(new In().f().apply().asInstanceOf[Th].apply())
}
