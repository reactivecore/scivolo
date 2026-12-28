object Use:
  def main(args: Array[String]): Unit =
    println(M.m[Int](Option(3))); println(M.m[Int](3)); println(M.m[String](Map("a" -> List("b")))); println(M.m[String]("a"))
    println(M.m[String]((x: String) => 1))
    println(M.n[Int](List[Int](1))); println(M.n[Int](List[Option[Int]](None))); println(M.n[Int](Some[Int](9)))
    println(M.n[Int](Option(9))); println(M.n[Int]((1, 2))); println(M.n[Int]((x: Int) => "a")); println(M.n[Int](List(1, 2))); println(M.n[Int]((Option(1), 2)))
    println(M.u[Option[Int], Int]); println(M.u[Int, Int]); println(M.u[Map[Option[Int], String], Int]); println(M.u[List[(Int, Int)], Int])
    println(M.g[Int](List(1))); println(M.g[Option[Int]](List(1))); println(M.g[Int](Map(1 -> 2))); println(M.g[Int](Option(1))); println(M.g[Int](List(List(1))))
