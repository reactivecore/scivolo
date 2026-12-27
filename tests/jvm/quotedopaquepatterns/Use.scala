object Use:
  def main(args: Array[String]): Unit =
    println(List(M.ty[Int], M.ty[M.O], M.ty[List[Int]], M.ty[M.B[Int]], M.ty[M.B[M.O]], M.ty[List[M.O]], M.ty[String]).mkString(" / "))
    println(List(M.ex(1), M.ex(M.o), M.ex(List(1)), M.ex(List[M.O](M.o)), M.ex("s")).mkString(" / "))
