import macrooverloads.*

@main def macrooverloadsMain(): Unit = {
  val iso = new PIso[Int, Int, String, String]
  println(Macros.compose(iso, new PLens[String, String, Char, Char]))
  println(Macros.compose(iso, new PIso[String, String, Char, Char]))
  println(Macros.compose(iso, new POpt[String, String, Char, Char]))

  val ints = new PIso[Int, Int, Int, Int]
  println(Macros.pick(ints, "a"))
  println(Macros.pick(ints, 1))
}
