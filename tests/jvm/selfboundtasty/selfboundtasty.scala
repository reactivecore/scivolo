import lib.Builder

final class Named(val name: String) extends Builder[Named]

object selfboundtasty {
  def rename[PR <: Builder[PR]](b: Builder[PR]): String = b.me.name + "!"

  def main(args: Array[String]): Unit = {
    val n = new Named("x")
    println(n.me.name)
    println(n.described)
    println(rename(n))
  }
}
