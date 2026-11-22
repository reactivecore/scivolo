object Trees:
  class Tree[+T]:
    override def toString = getClass.getSimpleName
  class InferredTypeTree[+T] extends Tree[T]
  abstract class Instance[T]:
    type Tree = Trees.Tree[T]
    type InferredTypeTree = Trees.InferredTypeTree[T]

object tpd extends Trees.Instance[String]

import Trees.*

class U:
  import tpd.*
  def make: Tree = InferredTypeTree()

@main def aliasshadowedproxies = println(U().make)
