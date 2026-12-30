object Use {
  def main(args: Array[String]): Unit = {
    lists.wrap(List(5)) match { case h :: _ => println(h + 1); case _ => }
    lists.pair(1, List(7)) match { case (x, h :: _) => println(h + x); case _ => }
    Shapes.named match { case (n, s) => println(s * n + Shapes.named.a) }
    Shapes.full match { case None => println("none"); case Some(v) => println(v + 1) }
    println(Shapes.Inner.twice(1))
    println(Unions().of(Unions.t))
  }
}
