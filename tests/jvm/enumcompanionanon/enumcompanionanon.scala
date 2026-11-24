enum E(val active: Boolean = true):
  case A
  case B extends E(false)
  case C
  case D extends E(false)
object E:
  def from(n: Int): Option[E] = if n < E.values.length then Some(fromOrdinal(n)) else None

object Test:
  def main(args: Array[String]): Unit =
    for e <- E.values do println(s"$e ${e.active} ${e.getClass.getName}")
