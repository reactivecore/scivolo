import scala.compiletime.{constValue, erasedValue}

class Foo
class Box[T <: Foo, U]

object Arity:
  inline def labels[L <: Tuple]: List[String] = inline erasedValue[L] match
    case _: EmptyTuple => Nil
    case _: (h *: t) => constValue[h].toString :: labels[t]

object Kinds:
  def f(x: Any): Int = x match
    case _: Box[t, u] => 1
    case _: List[a] => 2
    case _ => 0
  type F[X] = X match
    case Box[t, u] => t
    case Option[a] => a
