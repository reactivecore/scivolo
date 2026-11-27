import scala.deriving.Mirror

trait Generic[T]:
  type Repr

object Generic:
  type Repr[T, M, Elems] = M match
    case Mirror.Sum { type MirroredType = T } => Int
    case Mirror.Product { type MirroredType = T } => Elems

  transparent inline def apply[T](using m: Mirror.Of[T]) = new Generic[T] {
    type Repr = Generic.Repr[T, m.type, m.MirroredElemTypes]
  }

trait Parent:
  case class Nested(i: Int, s: String)

trait Child extends Parent:
  val gen = Generic[Nested]
