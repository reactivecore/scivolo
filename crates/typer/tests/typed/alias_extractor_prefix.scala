object Trees {
  abstract class Tree[T]
  abstract class GenericApply[T](val fun: Tree[T], val args: List[Tree[T]]) extends Tree[T]
  object GenericApply {
    def unapply[T](tree: Tree[T]): Option[(Tree[T], List[Tree[T]])] = tree match {
      case tree: GenericApply[T] => Some((tree.fun, tree.args))
      case _ => None
    }
  }
  case class Block[T](stats: List[T], expr: T)

  class Instance[T] {
    type GenericApply = Trees.GenericApply[T]
  }
}

object untpd extends Trees.Instance[Int]

object tpd {
  type Block = Trees.Block[Int]
}

class Outer {
  case class Inner(x: Int)
}

class Paths(val t: Outer) {
  type A = t.Inner
  def inner(a: Any): Int = a match {
    case A(x) => x
    case _ => 0
  }
}

object AliasExtractorPrefix {
  def toApplyList(tree: untpd.GenericApply): List[untpd.GenericApply] =
    tree match {
      case untpd.GenericApply(fun: untpd.GenericApply, args) => toApplyList(fun) :+ tree
      case _ => List(tree)
    }

  def block(t: Any): Any = t match {
    case tpd.Block(_, expr) => expr
    case _ => 0
  }

  import tpd.*
  def imported(t: Any): Int = t match {
    case Block(stats, _) => stats.length
    case _ => 0
  }
}
