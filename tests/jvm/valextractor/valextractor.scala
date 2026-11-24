object Parts:
  def unapply(n: Int): PartsExtractor = PartsExtractor(if n > 0 then List(n, n) else Nil)

final class PartsExtractor(val get: List[Int]) extends AnyVal:
  def isEmpty: Boolean = get.isEmpty

case class Typ(n: Int, decomposed: Boolean = true)

def decompose(n: Int): List[Typ] = n match
  case Parts(parts) => parts.map(Typ(_, decomposed = true))
  case _            => Nil

@main def valextractor(): Unit =
  println(decompose(2))
  println(decompose(0))
