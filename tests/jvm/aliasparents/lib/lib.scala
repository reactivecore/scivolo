package trees

object Trees:
  abstract class Tree[T](val tag: String)
  abstract class Instance[T]:
    type Tree = Trees.Tree[T]

object untpd extends Trees.Instance[Int]:
  case class Leaf(n: Int) extends Tree("leaf")
