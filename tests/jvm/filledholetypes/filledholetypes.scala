@main def filledholetypes(): Unit = {
  println(Macros.negated(3))
  println(Macros.named(1) + " " + Macros.named(5))
  println(Macros.parsed("12") + Macros.parsed("x"))
}
