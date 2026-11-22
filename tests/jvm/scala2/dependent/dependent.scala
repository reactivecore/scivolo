import dependent.{Aliases, Lib, Rep}
import dependent.Lib.tagOps

object Dependent {
  def main(args: Array[String]): Unit = {
    val s: String = Lib.make[Int](3)
    println(s)
    val l: List[String] = Lib.make[List[Int]](2)
    println(l)
    println(Lib.twice(Rep.intRep)("x"))
    val p: (String, String) = Lib.pair(Rep.intRep, Rep.intRep)
    println(p)
    val t: "t" = Lib.same("t")
    println(t)
    println(Rep.listRep[Int].show(List("a", "b")))
    println(Lib.tagged(Aliases.tag))
    println(Aliases.tag.shout)
    class Named(val name: String) { def size: Int = name.length * 2 }
    println(Lib.sized(new Named("abc")))
  }
}
