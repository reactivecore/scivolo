@main def librarymembers(): Unit =
  // Members of a value in the bounds and types of others, seen after inlining.
  println(name(bounded(service)))
  println(name(above(service)))
  println(name(id(service)))
  println(name(list(service)))
  println(name(function(service)))
  println(name(inner(service)))
  println(name(kind(kinds)))
  // A variable that the library bounds by Any, and one of another call.
  val r = me(of(shut(Own("s")) :: Nil).me)
  println(r)
  // A member as the type of a local value of an inline method.
  println(names(local(Own(A())), List(B())))
