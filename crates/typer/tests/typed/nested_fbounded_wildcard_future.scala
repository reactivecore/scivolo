//> using options -source future
trait Node[+N <: Node[N]]:
  type Child <: N
  def child: Child
class L extends Node[L]:
  type Child = L
  def child: L = this
def node[N <: Node[N]](n: N): String = "node"
def node(n: Any): String = "any"
def nested(nn: Node[? <: Node[? <: Node[?]]]): String = node(nn.child)
