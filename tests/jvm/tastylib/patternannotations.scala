class Tree
class DefDef(val n: Int) extends Tree

object PatternAnnotations:
  def other(xs: List[Tree]): List[Int] = xs.collect { case d: DefDef @unchecked => d.n }

  def pairs(stats: List[Tree]): Map[Int, DefDef] =
    lazy val defs: Map[Int, DefDef] = stats.collect {
      case stat: DefDef @unchecked if stat.n > 0 =>
        (stat.n, stat)
    }.toMap
    defs
