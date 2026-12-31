@main def unionmembers(): Unit =
  // Two classes with a refinement, two members of values that are no paths, and one of each.
  println(name(shut(if true then of(B()) else of(B()))))
  println(name(shut(if true then Hold(B()).e else Hold(B()).e)))
  println(name(shut(if true then Hold(B()).e else of(B()))))
  println(name(shut(if true then of(B()) else Hold(B()).e)))
  println(name(shut(if true then Hold(B()).d else Hold(B()).e)))
  val v = of(B())
  println(name(shut(if true then v else of(B()))))
  // A member seen from a value typed by an applied alias.
  println(name(List(shut(of(B()).me))))
  println(name(shut(of(B()).me) :: Nil))
  println(name(List(shut(of(B())))))
