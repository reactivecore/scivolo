trait P
trait Q

class Show[A](val name: String)
object Show:
  given companion: [A] => Show[A] = Show("companion")

class Eat[-A](val name: String)
object Eat:
  given companion: [A] => Eat[A] = Eat("companion")

def eaten[A](using eat: Eat[A | P]): String = eat.name
def both[A](using show: Show[A & P]): String = show.name

object Outer:
  given show: [A] => Show[A] = Show("outer")
  given eat: [A] => Eat[A] = Eat("outer")

  object Inner:
    given show: Show[Int] = Show("inner")
    given eat: Eat[Q] = Eat("inner")

    def element(a: Any): String = a match
      case _: List[t] => summon[Show[t]].name
      case _ => "none"
    def list(a: Any): String = a match
      case _: List[t] => summon[Show[List[t]]].name
      case _ => "none"
    def text(a: List[? <: String]): String = a match
      case _: List[t] => summon[Show[t]].name

    val united = List(eaten, both)

@main def approximatedgivens(): Unit =
  println(Outer.Inner.element(List(1)))
  println(Outer.Inner.list(List(1)))
  println(Outer.Inner.text(Nil))
  println(Outer.Inner.united)
