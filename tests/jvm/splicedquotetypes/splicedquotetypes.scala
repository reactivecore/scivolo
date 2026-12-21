/** Prints `s` without the package the test harness puts the program into. */
def printed(s: String): Unit = println(s.replace("program_splicedquotetypes.", ""))

@main def splicedquotetypes(): Unit = {
  printed(Macros.kind(1))
  printed(Macros.kind("a"))
  printed(Macros.nested(1))
  printed(Macros.nested(List("a")))
  printed(Macros.two(1, "b"))
  printed(Macros.two(List(1), 'c'))
  printed(Macros.higher[List, Int](List(1)))
  printed(Macros.higher[[X] =>> Either[String, X], Int](Right(1)))
  printed(Macros.locals(1))
  printed(Macros.locals(List("a")))
  printed(Macros.inType[Int])
  printed(Macros.patterns(1))
  printed(Macros.patterns(Option("a")))
  printed(Macros.staged(1))
  printed(Macros.staged("s"))
}
