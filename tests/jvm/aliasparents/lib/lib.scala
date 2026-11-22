package top.trees

object Trees:
  abstract class Tree[T](val tag: String):
    def tpe: T
  abstract class Instance[T]:
    type Tree = Trees.Tree[T]

object untpd extends Trees.Instance[Int]:
  case class Leaf(n: Int) extends Tree("leaf"):
    def tpe = n

object tpd extends Trees.Instance[String]:
  case class Named(name: String) extends Tree("named"):
    def tpe = name

case class Holder(expr: tpd.Tree)
