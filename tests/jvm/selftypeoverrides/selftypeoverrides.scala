import ast.{TreeInfo, Trees}
import ast.Trees.*

trait UntypedInfo extends TreeInfo[Untyped] { self: Trees.Instance[Untyped] =>
  import plain.*
  override def unsplice(tree: Tree): Tree = Leaf[Untyped]("unspliced " + tree.name)
}

object plain extends Trees.Instance[Untyped] with UntypedInfo

object tpd extends Trees.Instance[String]:
  class TypedTreeCopier extends TreeCopier:
    def postProcess(tree: Tree, copied: ast.untpd.Tree): copied.ThisTree[String] =
      Leaf[String]("copied " + copied.name).asInstanceOf[copied.ThisTree[String]]
  case class ModuleDef(name: String) extends MemberDef:
    type ThisTree[+T <: Untyped] <: Trees.NameTree[T] & Trees.MemberDef[T] & ModuleDef

object reflectImpl extends ast.Reflect:
  type Node = String
  def same[N <: Node](n: N): N = (n + "!").asInstanceOf[N]

object Selftypeoverrides:
  def main(args: Array[String]): Unit =
    println(plain.describe(Leaf[Untyped]("t")))
    println(tpd.TypedTreeCopier().copy(Leaf[String]("t")).name)
    println(tpd.ModuleDef("m").name)
    println(reflectImpl.call("node"))
    println(reflectImpl.same("own"))
