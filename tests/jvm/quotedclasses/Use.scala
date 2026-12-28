
object Use2:
  class C { def m: String = { val f = () => q.M.p; f() } }

object Use { def main(args: Array[String]): Unit = println(new Use2.C().m) }
