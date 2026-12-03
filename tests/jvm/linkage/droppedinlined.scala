package droppedinlined

import scala.deriving.Mirror

trait Generic[T]:
  type Repr

object Generic:
  transparent inline def apply[T](using m: Mirror.Of[T]) = new Generic[T] {
    type Repr = m.MirroredElemTypes
  }

object O {
  {
    case object C
    Generic[C.type]
  }
}
