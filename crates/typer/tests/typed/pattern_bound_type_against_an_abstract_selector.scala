class Untyped
abstract class Tree[+T <: Untyped]
sealed trait WithEnd[+T <: Untyped]:
  self: PackageDef[T] | NamedDef[T] =>
  final def withEnd(): self.type = self
class PackageDef[+T <: Untyped] extends Tree[T] with WithEnd[T]
class NamedDef[+T <: Untyped] extends Tree[T] with WithEnd[T]

object Markers:
  def mark[T <: Tree[Untyped]](last: T): T =
    last match
      case last: WithEnd[t] => last.withEnd()
      case _ =>
    last
