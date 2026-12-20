@main def inlinedidentifiers(): Unit =
  println((Quoted.quoted(3), Quoted.quoted(4), Quoted.quotedTop(3), Quoted.quotedTop(4)))
  println((Lib.local(Some("A")), Lib.member(Some("O")), Lib.top("A"), Lib.param("A", "A")))
  println((Lib.local(Some("B")), Lib.member(Some("B")), Lib.top("B"), Lib.param("B", "A")))
