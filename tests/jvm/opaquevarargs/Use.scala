object Use:
  def main(args: Array[String]): Unit =
    println(M.sum(M.mk(1), M.mk(2)))
    println(M.sum(List(M.mk(3), M.mk(4))*))
    println(M.sum())
    println(M.sumInline(M.mk(5), M.mk(6)))
    println(M.sumInline(List(M.mk(7))*))
    println(M.choose(true, M.mk(8), M.mk(9)))
    println(M.matched(M.mk(1)) + M.matched(List(M.mk(1))*))
