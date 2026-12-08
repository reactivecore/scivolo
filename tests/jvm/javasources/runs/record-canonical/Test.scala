object Test:
  def main(args: Array[String]): Unit =
    val r = R(1, "hello")
    println(s"${r.i} ${r.s}")
    val q = Q(1, new A.Foo())
    println(s"${q.i} ${q.f.tag()}")
