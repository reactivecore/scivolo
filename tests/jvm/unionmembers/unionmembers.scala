@main def unionmembers(): Unit =
  // Two classes with a refinement, two members of values that are no paths, and one of each.
  println(name(shut(if true then of(B()) else of(B()))))
  println(name(shut(if true then Hold(B()).e else Hold(B()).e)))
  println(name(shut(if true then Hold(B()).e else of(B()))))
  println(name(shut(if true then of(B()) else Hold(B()).e)))
  println(name(shut(if true then Hold(B()).d else Hold(B()).e)))
  val v = of(B())
  println(name(shut(if true then v else of(B()))))
  // The union of the cases of a `match` or `try` is not taken for one of its parts.
  val i = 1
  println(name(shut(i match { case 1 => Hold(B()).e; case _ => of(B()) })))
  println(name(shut(i match { case _ => Hold(B()).e })))
  println(name(shut(try of(B()) catch case _: Exception => Hold(B()).e)))
  println(name(shut(if i == 1 then of(B()) else if i == 2 then of(B()) else Hold(B()).e)))
  val r = shut(i match { case 1 => of(B()); case _ => Hold(B()).e })
  println(name(r))
  // A type member that a class defines.
  val p = shut(of(pair(Own(B()))))
  println(name(p))
  println(name(get(if true then of(1) else of(shut(Ow(1))))))
  // Equal parts, one by the name that a library gives its class.
  println(Map(1 -> key(if i == 1 then fixed else Fixed(3))).map((k, v) => k + v))
  val f = List(fn(if i == 1 then same(1) else same(2)))
  println(f.head(8))
  // A member seen from a value typed by an applied alias.
  println(name(List(shut(of(B()).me))))
  println(name(shut(of(B()).me) :: Nil))
  println(name(List(shut(of(B())))))
  // A member that two sides alias to other types, one of them not inferred yet.
  println(kind((if i == 1 then boxed else Boxed("s")).y))
  println(kind((if i == 1 then Boxed("s") else boxed).y))
  println(kind((i match { case 1 => boxed; case _ => Boxed("s") }).v))
  val y = (if i == 1 then boxed else Boxed("s")).y
  println(kind(y))
  // The result of a transparent inline method, whose argument goes out of scope.
  println(kind(got(owner)) + ", " + kind(mine(owner)) + ", " + kind(got(three)) + ", " + kind(got(stored)))
