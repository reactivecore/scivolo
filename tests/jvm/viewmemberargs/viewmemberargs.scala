class Verb(name: String) {
  def in(f: => Any): Unit = f
}
class Matcher[T]
class BeWord
class Wrap[T](left: T) {
  def should(m: Matcher[T]): String = "matcher"
  def should(b: BeWord): String = "be"
}
class VerbString(left: String) {
  def should(f: => Unit): Unit = { println(left); f }
  def should(b: BeWord): String = "be"
}
trait Low { implicit def verb(s: String): VerbString = new VerbString(s) }
object Spec extends Low {
  implicit def wrap[T](t: T): Wrap[T] = new Wrap[T](t)
  implicit def in(s: String): Verb = new Verb(s)
}
import Spec.*

@main def viewmemberargs(): Unit =
  "a" should {
    "b" in {
      def check(s: String, f: String => String = _.flatMap(c => c.toString + "-")): Unit = println(f(s))
      check("ab")
    }
  }
