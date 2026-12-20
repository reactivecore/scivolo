import scala.annotation.unused
import scala.collection.mutable

object Annotatedselectors {
  private val backing = mutable.Map("a" -> 1)
  def one(): Int = { println("one"); 1 }

  def main(args: Array[String]): Unit = {
    val _ = backing.remove("a"): @unused
    val _ = one(): @unused
    val (a, b) = (one(), "b"): @unused
    val Some(c) = Option(3): @unchecked @unused
    val List(d) = List(4): @unused
    println(s"$a$b$c$d $backing")
  }
}
