sealed trait Site:
  val method: Node

final case class Known(method: Node, depth: Int) extends Site

object Inline:
  def run(site: Known): Int =
    site.method.maxLocals = site.method.maxLocals + site.depth
    site.method.maxLocals

@main def fieldassign(): Unit =
  val n = Node()
  n.maxLocals = 2
  println(Inline.run(Known(n, 3)))
