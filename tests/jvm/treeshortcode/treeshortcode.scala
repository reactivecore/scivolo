object treeshortcode:
  def main(args: Array[String]): Unit =
    val x = 10
    println(Show.short(x + 1))
    println(Show.full(x + 1))
    println(Show.short(List.empty[java.util.UUID]))
    println(Show.full(List.empty[java.util.UUID]))
    println(Show.short { val m: Map[String, Option[Int]] = Map.empty; m.size })
    println(Show.full { val m: Map[String, Option[Int]] = Map.empty; m.size })
    println(Show.short((s: String) => s.length: Long))
    println(Show.full((s: String) => s.length: Long))
