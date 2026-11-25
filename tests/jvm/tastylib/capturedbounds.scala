import scala.language.implicitConversions

class Animal
class Dog extends Animal
class Puppy extends Dog
class Pen[T >: Puppy <: Animal](val t: T)

object Fmt {
  opaque type Shown = Any
  trait Show[-T] { def show(x: T): Shown }
  given toShown[T](using s: Show[T]): Conversion[T, Shown] = s.show(_)
  given Show[Pen[?]] = x => x.t.toString
  def i(args: Shown*): String = args.mkString
}

import Fmt.{*, given}

object Captures {
  def narrow(p: Pen[? >: Puppy <: Dog]): String = i(p)
  def wide(p: Pen[? >: Dog <: Animal]): String = i(p)
}
