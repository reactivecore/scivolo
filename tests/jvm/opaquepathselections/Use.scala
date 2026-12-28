object Ids:
  opaque type Id = Int
  val x: Ids.Id = 4
  val y: Int = M.inc(x)
object Use { def main(args: Array[String]): Unit = println(Ids.y) }
