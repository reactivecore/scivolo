@main def inlinequotepatterns(): Unit = {
  println(Macros.direct)
  println(Macros.kind(1))
  println(Macros.kind("ab".length))
  println(Macros.kind(true))
}
