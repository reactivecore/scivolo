abstract class Tree[-T](val name: String):
  type ThisTree[T1] <: Tree[T1]
  def withTypeUnchecked(tpe: String): ThisTree[String] = this.asInstanceOf[ThisTree[String]]

abstract class MemberDef[-T](name: String) extends Tree[T](name):
  type ThisTree[T1] <: MemberDef[T1]

class ValDef[-T](name: String) extends MemberDef[T](name):
  type ThisTree[T1] = ValDef[T1]

class Copier:
  def postProcess(tree: String, copied: Tree[Any]): copied.ThisTree[String] =
    copied.withTypeUnchecked(tree)
  def postProcess(tree: String, copied: MemberDef[Any]): copied.ThisTree[String] =
    copied.withTypeUnchecked(tree)

@main def thistrees =
  val v = ValDef[Any]("v")
  val copied: ValDef[String] = Copier().postProcess("x", v)
  println(copied eq v)
  println(copied.name)
