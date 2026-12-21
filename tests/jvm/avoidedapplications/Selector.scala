package selector

sealed trait Tree:
  def same: Selector[this.type] = this match
    case n: Node => n
    case l: Leaf => l

type Selector[X <: Tree] = X match
  case Node => Node
  case Leaf => Leaf

case class Node(v: Int) extends Tree
case class Leaf(v: Int) extends Tree

def test(): Unit =
  println(Some(Node(1)).map(x => x.same))
