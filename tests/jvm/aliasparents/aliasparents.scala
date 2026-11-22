import trees.{Holder, Trees, tpd, untpd}

def tag(t: untpd.Tree): String = t.tag
def same(t: Trees.Tree[Int]): Trees.Tree[Int] = t
def tpe(h: Holder): String = h.expr.tpe

object Aliasparents:
  def main(args: Array[String]): Unit =
    println(tag(untpd.Leaf(1)))
    println(same(untpd.Leaf(2)))
    println(tpe(Holder(tpd.Named("x"))).length)
