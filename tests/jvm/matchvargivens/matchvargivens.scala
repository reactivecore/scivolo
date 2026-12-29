// Givens whose parameters and types are match types of their type variables.
import scala.compiletime.testing.typeChecks

type Elem[X] = X match
  case List[t] => t
  case Option[t] => t
  case _ => X

class Leaf
class Mark

// Two givens ask for each other's types through match types, one with a match type result.
trait Knot[T]
class KnotOf[T] extends Knot[T]
type KnotMatch[X] <: Knot[X] = X match
  case Int => KnotOf[X]
  case _ => Knot[X]
object Knot:
  given union: [A, B] => (x: Knot[A]) => KnotMatch[A | B] = KnotOf[A | B]().asInstanceOf[KnotMatch[A | B]]
  given marked: [A] => (x: Knot[Elem[A]]) => Knot[A & Mark] = KnotOf()

def knot[T](t: T)(using x: Knot[Elem[T]]): String = "knot"

// The bound `Leaf` of `A` does not reduce `Elem[A]` to `A`.
class Shown[T](val text: String)
trait LowShown:
  given low: [A] => Shown[A] = Shown("low")
object Shown extends LowShown:
  given marked: [A] => (x: Shown[Elem[A]]) => Shown[A & Mark] = Shown("marked " + x.text)
  given leaf: Shown[Leaf] = Shown("leaf")

def shown[T](t: T)(using x: Shown[Elem[T]]): String = x.text
def shownMarked[T](t: T)(using x: Shown[T & Mark]): String = x.text

// A union, an intersection and a match type nested in one search.
trait Path[T]:
  def text: String
trait LowPath:
  given list: [A] => Path[List[A]]:
    def text = "list"
  given leaf: Path[Leaf]:
    def text = "leaf"
object Path extends LowPath:
  given union: [A, B] => (x: Path[A]) => Path[A | B]:
    def text = "union " + x.text
  given marked: [A] => (x: Path[Elem[A]]) => Path[A & Mark]:
    def text = "marked " + x.text

def path[T](t: T)(using x: Path[T]): String = x.text

@main def matchvargivens =
  println(typeChecks("knot(Leaf())"))
  println(shown(Leaf()))
  println(shown(List(Leaf())))
  println(shownMarked(Leaf()))
  println(shownMarked(List(1)))
  println(path(Leaf()))
  println(path(List(1)))
  println(typeChecks("path(Mark())"))
