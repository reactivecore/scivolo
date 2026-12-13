//> using options -Yexplicit-nulls

object Test {
  def main(args: Array[String]): Unit = {
    val r = {
      class L { override def toString = "L" }
      val xs = new java.util.ArrayList[L]()
      xs.add(new L)
      xs.get(0)
    }
    val flexible: Object = r
    println(flexible)
    println(r == null)
  }
}
