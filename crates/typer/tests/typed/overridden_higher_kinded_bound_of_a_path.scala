class Untyped

object Use:
  def finalizeDef(md: Trees.MemberDef[Untyped], mods: Int): md.ThisTree[Untyped] =
    md.withMods(mods).setComment(Some("c"))

object Trees:
  abstract class Tree[+T <: Untyped]:
    type ThisTree[T <: Untyped] <: Tree[T]

  trait DefTree[+T <: Untyped] extends Tree[T]:
    type ThisTree[+T <: Untyped] <: DefTree[T]
    def withMods(m: Int): ThisTree[Untyped] = this.asInstanceOf[ThisTree[Untyped]]

  abstract class MemberDef[+T <: Untyped] extends DefTree[T]:
    type ThisTree[+T <: Untyped] <: MemberDef[T]
    def setComment(c: Option[String]): this.type = this
