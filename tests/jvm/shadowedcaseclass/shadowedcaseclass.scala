trait Path[T]:
  type Child[X] = List[X]

object Path:
  case class Child[T](value: T) extends Path[T]

trait Aliases:
  type Leaf = List[Int]

case class Leaf(value: Int)
object Leaf extends Aliases

class Outer:
  case class Outer(x: Int)
  def make: Outer = Outer(1)

@main def shadowedcaseclass =
  val c = Path.Child(1)
  println(c.copy(value = 2))
  println(Path.Child.unapply(c).value)
  println(Leaf(3))
  println(new Outer().make.copy(x = 4))
