package lib
trait Tag { type P; type L[X]; def p: P }
class ListTag extends Tag { type P = Int; type L[X] = List[X]; def p = 41 }
object aliases:
  type Two = Tag { type L[X] = List[X]; type P = Int }
object Dep:
  def plain(t: Tag { type P = Int }): List[t.P] = List(t.p)
  def aliased(t: aliases.Two): Option[t.P] = Some(t.p)
  def pair(t: aliases.Two)(x: t.P): (t.P, t.P) = (t.p, x)
