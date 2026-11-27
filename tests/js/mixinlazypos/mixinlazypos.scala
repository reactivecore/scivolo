trait B { def b: Int = 1 }
trait C { object Q { def q: Int = 9 } }
class Impl(val base: Int) extends B with C
object Main { def main(args: Array[String]): Unit = println(new Impl(1).Q.q) }
