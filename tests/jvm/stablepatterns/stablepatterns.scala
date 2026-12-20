@main def stablepatterns(): Unit =
  Mac.check.foreach(println)
  println(Mac.inl(Some("A")) + " " + Mac.inl(Some("B")) + " " + Mac.inl(None))
  println(Mac.inl2(Some("O")) + " " + Mac.inl2(Some("L")) + " " + Mac.inl2(Some("B")))
  println(Mac.inlp("a", "a") + " " + Mac.inlp("a", "b"))
  val w = "A"
  println(Mac.pass(Option("B") match { case Some(`w`) => "w"; case _ => "no" }))
