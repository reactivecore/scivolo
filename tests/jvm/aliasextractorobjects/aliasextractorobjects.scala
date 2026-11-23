object Trees {
  abstract class Tree[T]
  abstract class GenericApply[T](val fun: Tree[T], val args: List[Tree[T]]) extends Tree[T]
  object GenericApply {
    def unapply[T](tree: Tree[T]): Option[(Tree[T], List[Tree[T]])] = tree match {
      case tree: GenericApply[T] => Some((tree.fun, tree.args))
      case _ => None
    }
  }
  class Apply[T](fun: Tree[T], args: List[Tree[T]]) extends GenericApply[T](fun, args) {
    override def toString = s"Apply($fun, $args)"
  }
  class Ident[T](name: String) extends Tree[T] { override def toString = name }

  class Instance[T] {
    type GenericApply = Trees.GenericApply[T]
  }
}

object untpd extends Trees.Instance[Int]

object aliasextractorobjects {
  def toApplyList(tree: untpd.GenericApply): List[untpd.GenericApply] =
    tree match {
      case untpd.GenericApply(fun: untpd.GenericApply, args) => toApplyList(fun) :+ tree
      case _ => List(tree)
    }

  def main(args: Array[String]): Unit = {
    val f = new Trees.Ident[Int]("f")
    val inner = new Trees.Apply[Int](f, List(new Trees.Ident[Int]("x")))
    println(toApplyList(new Trees.Apply[Int](inner, Nil)))
  }
}
