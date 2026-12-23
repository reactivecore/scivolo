@main def inlinequotepatterns(): Unit = {
  println(Macros.direct)
  println(Macros.kind(1))
  println(Macros.kind("ab".length))
  println(Macros.kind(true))
  println(Macros.swap((1, "x")))
  println(Macros.swap(3))
  println(Macros.pairs((1, 2), (true, "s")))
  println(Macros.pairs(5, ("a", 'c')))
  println(Macros.isA[String](1))
  println(Macros.isA[String]("s"))
  println(Macros.abs(scala.math.abs(2)))
  println(Macros.abs(scala.math.abs(-2)))
}
