//> using options -Yexplicit-nulls
import java.util.function.Supplier

object flexibleescapes {
  def main(args: Array[String]): Unit = {
    val a: Supplier[String] = () => { println("a"); "a" }
    val b: Supplier[Integer] = () => { println("b"); Integer.valueOf(1) }
    val toForce: List[Supplier[?]] = List(a, b)
    toForce.foreach(_.get())
    println(toForce.map(_.get()).mkString(","))
  }
}
