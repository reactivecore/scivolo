import top.trees.{Holder, Trees, tpd, untpd}
import top.trees.tpd.Tree

def tag(t: untpd.Tree): String = t.tag
def same(t: Trees.Tree[Int]): Trees.Tree[Int] = t
def tpe(h: Holder): String = h.expr.tpe
def imported(t: Tree): String = t.tpe

object Aliasparents:
  def main(args: Array[String]): Unit =
    println(tag(untpd.Leaf(1)))
    println(same(untpd.Leaf(2)))
    println(tpe(Holder(tpd.Named("x"))).length)
    println(imported(tpd.Named("yz")).length)
