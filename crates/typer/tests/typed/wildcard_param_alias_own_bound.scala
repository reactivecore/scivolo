trait Node[+N <: Node[N]]:
  type Child <: N
  def child: Child
def node[N <: Node[N]](n: N): String = "node"
def node(n: Any): String = "any"
val nn: Node[? <: Node[?]] = ???
def test: String = node(nn.child)
