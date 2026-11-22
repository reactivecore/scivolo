class Context

object Trees:
  abstract class Tree[+T]
  case class Literal[+T](const: Int) extends Tree[T]
  abstract class Instance[T]:
    type Tree = Trees.Tree[T]
    type Literal = Trees.Literal[T]

object tpd extends Trees.Instance[String]:
  def Literal(const: Int)(using Context): Literal = Trees.Literal(const + 100)

import tpd.*

def constOf(tree: Tree): Int = tree match
  case Literal(c) => c
  case _ => -1

@main def aliasextractors =
  given Context = Context()
  println(constOf(Trees.Literal[String](0)))
  println(constOf(Literal(1)))
