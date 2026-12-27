object Use:
  def main(args: Array[String]): Unit =
    val l = List(M.o)
    println(List(M.inlined(M.o), M.inlined(List[M.O](M.o)), M.inlined(l), M.inlined(List("s"))))
    println(List(M.value(M.o), M.value(List[M.O](M.o)), M.value(l), M.value(1)))
    println(List(M.of(M.o), M.of[M.O](M.o), M.of(l), M.of(1)))
    println(List(N.inlined(M.o), N.inlined(List[M.O](M.o)), N.inlined(l), N.inlined(List(1))))
    println(List(N.value(M.o), N.value(List[M.O](M.o)), N.value(l), N.value(1)))
    println(List(N.of(M.o), N.of[M.O](M.o), N.of(l), N.of(1)))
