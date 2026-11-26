//> using scala 3.9.0
import scala.language.implicitConversions

trait Verb {
  trait ForVerb { def should(right: String): String }
  implicit def toForVerb(o: String): ForVerb = new ForVerb {
    def should(right: String): String = s"$o should $right"
  }
}

trait Matchers {
  extension [T](left: T) def should(n: Int): String = s"$left should be $n"
  extension [T](left: T) def should(b: Boolean): String = s"$left should hold $b"
}

object extensionfallback extends Verb with Matchers {
  def main(args: Array[String]): Unit = {
    println("a".should("b"))
    println("c".should(1))
    println(2.should(true))
  }
}
