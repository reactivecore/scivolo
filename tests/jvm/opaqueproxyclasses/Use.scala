@main def Use(): Unit =
  val plain = Ids.plain
  println(plain.i)
  val inferred: Ids.H = Ids.inferred
  println(inferred.next.i)
  val listed: List[Ids.H] = Ids.listed
  println(listed.head.i)
  val boxed: Ids.Box[Ids.H] = Ids.boxed
  println(boxed.i.i)
  val function: Ids.H => Ids.H = Ids.function
  println(function(plain).i)
  println(Ids.inner.j)
  val chosen: Ids.G = Ids.chosen(false)
  println(chosen.i)
  println(Ids.anonymous.next.i)
  println(Ids.twice.i)
  val nested: Ids.Inside.L = Ids.Inside.made
  println(nested.j)
  val named: Ids.Named.N = Ids.Named.made
  println(s"${named.i} ${named.name}")
  println(Ids.Named.both)
  println(Ids.late)
  println(Ids.Made.of(Ids.mk).next.i)
