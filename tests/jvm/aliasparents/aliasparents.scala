import trees.{Trees, untpd}

def tag(t: untpd.Tree): String = t.tag
def same(t: Trees.Tree[Int]): Trees.Tree[Int] = t

object Aliasparents:
  def main(args: Array[String]): Unit =
    println(tag(untpd.Leaf(1)))
    println(same(untpd.Leaf(2)))
