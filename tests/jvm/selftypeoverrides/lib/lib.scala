package ast

object Trees:
  type Untyped = String | Null
  abstract class Tree[+T <: Untyped]:
    type ThisTree[T <: Untyped] <: Tree[T]
    def name: String
  abstract class NameTree[+T <: Untyped] extends Tree[T]:
    type ThisTree[+T <: Untyped] <: NameTree[T]
  abstract class MemberDef[+T <: Untyped] extends NameTree[T]:
    type ThisTree[+T <: Untyped] <: MemberDef[T]
  class Leaf[+T <: Untyped](val name: String) extends Tree[T]:
    type ThisTree[T <: Untyped] = Leaf[T]
  abstract class Instance[T <: Untyped]:
    type Tree = Trees.Tree[T]
    type MemberDef = Trees.MemberDef[T]
    abstract class TreeCopier:
      protected def postProcess(tree: Tree, copied: untpd.Tree): copied.ThisTree[T]
      def copy(tree: Tree): Tree = postProcess(tree, Leaf[Untyped]("untyped"))

trait TreeInfo[T <: Trees.Untyped] { self: Trees.Instance[T] =>
  def unsplice(tree: Trees.Tree[T]): Trees.Tree[T] = tree
  def describe(tree: Tree): String = unsplice(tree).name
}

object untpd extends Trees.Instance[Trees.Untyped]

trait Reflect:
  type Node <: AnyRef
  def same[N <: Node](n: N): N
  def call(n: Node): Node = same(n)
