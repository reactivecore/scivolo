package selectablelib

trait Simple[T] extends Selectable {
  type Fields = NamedTuple.From[T]
  def selectDynamic(n: String): Any = n
}

type UnOption[T] = T match {
  case Option[t] => t
  case _         => T
}

final class Col[T](val name: String)

type Child[X] = X match {
  case Option[t] => Col[t]
  case _         => Col[X]
}

class Path[T](prefix: String) extends Selectable {
  type Fields = NamedTuple.Map[NamedTuple.From[UnOption[T]], Child]
  def selectDynamic(n: String): Any = Col[Any](prefix + n)
}
