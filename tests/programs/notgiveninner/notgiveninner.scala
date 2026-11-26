//> using scala 3.9.0
import scala.util.NotGiven

trait Show[T] { def show: String }

object Show {
  given plain[T](using NotGiven[Marked[T]]): Show[T] with { def show = "plain" }
  given marked[T](using Marked[T]): Show[T] with { def show = "marked" }
}

trait Marked[T]

class Outer {
  case class In(x: Int)
  case class Tagged(x: Int)
  given Marked[Tagged] with {}
}

class Suite {
  case class Row(x: Int)
  def run(): Unit = {
    println(summon[Show[Row]].show)
    println(summon[NotGiven[Row <:< Option[?]]] != null)
  }
}

object notgiveninner {
  def main(args: Array[String]): Unit = {
    val o = new Outer
    println(summon[Show[o.In]].show)
    println(summon[Show[o.Tagged]].show)
    new Suite().run()
  }
}
