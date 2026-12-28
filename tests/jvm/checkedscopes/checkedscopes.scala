// What the code of `typeChecks` in an inline method sees of its caller: the givens, class members
// and imports around the call, not its parameters and local definitions (#1508).
import scala.compiletime.testing.{typeCheckErrors, typeChecks}

object Checks {
  inline def checks(inline code: String): Boolean = typeChecks(code)
  inline def messages(inline code: String): List[String] =
    typeCheckErrors(code).map(_.message.takeWhile(_ != '-').trim)
  inline def nested(inline code: String): Boolean = checks(code)
  transparent inline def early(inline code: String): Boolean = typeChecks(code)

  inline def inBody(inline code: String): Boolean = {
    val local = 1
    given number: Long = 3L
    typeChecks(code)
  }
}

import Checks.*

class Base { val inherited = 1 }

class Caller(param: Int) extends Base {
  val member = 1
  type Member = Int

  def fromMembers = List(
    checks("member + 1"),
    checks("this.member"),
    checks("inherited"),
    checks("param"),
    checks("1: Member"),
    checks("absent")
  )

  def shadowed = {
    val member = "s"
    List(checks("member - 1"), checks("member.length"), member.isEmpty)
  }
}

class Parent(val sees: Boolean)
class Child(value: Int) extends Parent(checks("value")) {
  def this(text: String) = this(if (checks("text")) 1 else 2)
}

class Self(val sees: List[Boolean]) {
  val member = 1
  def this(plain: Int)(using context: Int) = this(List(checks("plain"), checks("context"), checks("member")))
}

object Imported { val imported = 1 }

def parameters(plain: Int)(using context: Int) = List(checks("plain"), checks("context"))

def pattern(o: Option[Int]) = o match {
  case Some(bound) => checks("bound") || bound < 0
  case None        => false
}

@main def checkedscopesMain(): Unit = {
  val local = 1
  println(checks("local + 1"))
  println(messages("local + 1"))
  println(nested("local + 1"))
  println(early("local + 1"))
  println(typeChecks("local + 1"))
  println(checks("val local = 1; local + 1"))

  println(new Caller(1).fromMembers)
  println(new Caller(1).shadowed)
  println(new Child(1).sees)
  println(new Self(1)(using 2).sees)
  println(parameters(1)(using 2))
  println(pattern(Some(1)))

  given text: String = "given"
  import Imported.*
  println(List(checks("summon[String]"), checks("text.length"), checks("imported + 1")))
  println(List(inBody("local"), inBody("summon[Long]"), inBody("number + 1")))
}
