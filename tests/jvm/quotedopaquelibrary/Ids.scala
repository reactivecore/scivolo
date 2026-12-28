object Ids:
  opaque type Id = Int
  opaque type Name = String
  opaque type Both = Int
  val id: Id = 1
  def same = id
  transparent inline def made: Id = id
  val name: Name = "a"
  val both: Both = 2
  object Both { given Shown[Both] = a => s"both $a" }
  object Nested { val id: Ids.Id = 3 }
  type Alias = Id
  type Paired[X] = (Id, X)
  type HolderAlias = Holder
  class Holder(val id: Id) { val ids = List(id); def swap(x: Id): Option[Id] = Some(x); type Inner = Id }

class Scope:
  opaque type Id = Int
  val id: Id = 4

trait Tagged:
  opaque type Tag = Int
  val tag: Tag = 5
object Tags extends Tagged

opaque type Top = Int
object Top { val one: Top = 1 }

object Exports { export Ids.Holder }
